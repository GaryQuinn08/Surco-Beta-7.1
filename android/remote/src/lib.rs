#[path = "../../../src/mobile_link.rs"]
mod mobile_link;

use anyhow::{Result, ensure};
use iroh::{EndpointAddr, defaults::prod::default_relay_map, endpoint::Connection};
use jni::{
    JNIEnv,
    objects::{JClass, JString},
};
use mobile_link::{ALPN, endpoint, transfer};
use std::{
    net::{Ipv4Addr, TcpListener},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    runtime::Builder,
    sync::{Mutex as AsyncMutex, Semaphore, oneshot},
    time::timeout,
};

struct Worker {
    route: String,
    network: i64,
    port: u16,
    stop: oneshot::Sender<()>,
}
static ACTIVE: Mutex<Vec<Worker>> = Mutex::new(Vec::new());

fn parse(route: &str) -> Result<(EndpointAddr, String)> {
    let mut fields = route.split('|');
    let id = fields.next().unwrap_or_default().parse()?;
    let relay = fields.next().unwrap_or_default().parse()?;
    let key = fields.next().unwrap_or_default();
    ensure!(
        fields.next().is_none() && key.len() == 48 && key.bytes().all(|b| b.is_ascii_hexdigit())
    );
    ensure!(default_relay_map().contains(&relay));
    Ok((EndpointAddr::new(id).with_relay_url(relay), key.to_owned()))
}

// Reuse one authenticated connection across streams, covers and downloads.
// A network handoff replaces the endpoint on the next request.
async fn serve(listener: TcpListener, addr: EndpointAddr, key: String) -> Result<()> {
    let listener = tokio::net::TcpListener::from_std(listener)?;
    let ep = endpoint(false).await?;
    let session = Arc::new(AsyncMutex::new(None::<Connection>));
    let slots = Arc::new(Semaphore::new(16));
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        let idle = tasks.is_empty();
        let next = async {
            if idle {
                timeout(Duration::from_secs(120), listener.accept()).await?
            } else {
                listener.accept().await
            }
            .map_err(anyhow::Error::from)
        };
        let (socket, _) = tokio::select! {
            result=next => result?,
            _=tasks.join_next(), if !tasks.is_empty() => continue,
        };
        let Ok(slot) = slots.clone().try_acquire_owned() else {
            continue;
        };
        let (ep, addr, key, session) = (ep.clone(), addr.clone(), key.clone(), session.clone());
        tasks.spawn(async move {
            let _slot = slot;
            let dial = async {
                let mut current = session.lock().await;
                if current.as_ref().is_none_or(|c| c.close_reason().is_some()) {
                    *current = Some(ep.connect(addr, ALPN).await?);
                }
                let conn = current.as_ref().unwrap().clone();
                drop(current);
                let (mut tx, rx) = conn.open_bi().await?;
                tx.write_all(key.as_bytes()).await?;
                Ok::<_, anyhow::Error>((tx, rx))
            };
            if let Ok(Ok((tx, rx))) = timeout(Duration::from_secs(22), dial).await {
                let _ = transfer(socket, tx, rx).await;
            }
        });
    }
}

fn bridge(route: String, network: i64) -> Result<i32> {
    let mut state = ACTIVE.lock().map_err(|_| anyhow::anyhow!("worker"))?;
    if route.is_empty() {
        state.clear();
        return Ok(0);
    }
    // Keep both music servers connected. Retire workers on the old network
    // without interrupting playback when the other catalog is refreshed.
    state.retain(|worker| worker.network == network && !worker.stop.is_closed());
    if let Some(worker) = state.iter().find(|worker| worker.route == route) {
        return Ok(worker.port.into());
    }
    ensure!(state.len() < 8);
    let (addr, key) = parse(&route)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let (stop, done) = oneshot::channel();
    std::thread::Builder::new()
        .name("Surco".into())
        .spawn(move || {
            if let Ok(rt) = Builder::new_current_thread().enable_all().build() {
                rt.block_on(async {
                    tokio::select! {
                        _=serve(listener,addr,key)=>{},
                        _=done=>{},
                    }
                });
            }
        })?;
    state.push(Worker {
        route,
        network,
        port,
        stop,
    });
    Ok(port.into())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_surco_player_Remote_open(
    mut env: JNIEnv,
    _: JClass,
    route: JString,
    network: i64,
) -> i32 {
    let Ok(value) = env.get_string(&route) else {
        return -1;
    };
    bridge(value.into(), network).unwrap_or(-1)
}

// Android's DNS servers follow the active network. Keep only the application
// context (never the activity) alive for as long as the native resolver.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_surco_player_Remote_init(
    env: JNIEnv,
    _: JClass,
    app: jni::objects::JObject,
) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let (Ok(vm), Ok(context)) = (env.get_java_vm(), env.new_global_ref(app)) {
            // SAFETY: The VM and this global application reference live until process exit.
            unsafe {
                iroh::dns::install_android_jni_context(
                    vm.get_java_vm_pointer().cast(),
                    context.as_obj().as_raw().cast(),
                )
            };
            std::mem::forget(context);
        }
    });
}
