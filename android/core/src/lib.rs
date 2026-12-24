//! Validation of the Surco library and accent-independent search for all sources.
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::{jintArray, jstring},
};
use serde_json::Value;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn fold(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn filter(text: &str, query: &str) -> Vec<i32> {
    let normalized = fold(query);
    let words: Vec<_> = normalized.split_whitespace().collect();
    text.lines()
        .enumerate()
        .filter_map(|(i, label)| {
            let row = fold(label);
            words.iter().all(|s| row.contains(s)).then_some(i as i32)
        })
        .collect()
}

fn catalog(data: &str) -> Option<String> {
    let mut root: Value = serde_json::from_str(data).ok()?;
    if root.get("server")?.as_bool()? != true {
        return None;
    }
    let songs = root.get_mut("songs")?.as_array_mut()?;
    let mut ids = std::collections::HashSet::new();
    songs.retain(|song| {
        let id = song["id"].as_str().unwrap_or("");
        id.len() == 64
            && id.bytes().all(|c| c.is_ascii_hexdigit())
            && song["bytes"]
                .as_u64()
                .is_some_and(|n| n > 0 && n < i64::MAX as u64)
            && song["title"].is_string()
            && ids.insert(id.to_owned())
    });
    serde_json::to_string(songs).ok()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_surco_player_Core_catalog(
    mut env: JNIEnv,
    _: JClass,
    input: JString,
) -> jstring {
    let Ok(raw) = env.get_string(&input) else {
        return std::ptr::null_mut();
    };
    let Some(clean) = catalog(&String::from(raw)) else {
        return std::ptr::null_mut();
    };
    env.new_string(clean)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_surco_player_Core_filter(
    mut env: JNIEnv,
    _: JClass,
    text: JString,
    query: JString,
) -> jintArray {
    let Ok(text) = env.get_string(&text) else {
        return std::ptr::null_mut();
    };
    let Ok(query) = env.get_string(&query) else {
        return std::ptr::null_mut();
    };
    let matches = filter(&String::from(text), &String::from(query));
    let Ok(array) = env.new_int_array(matches.len() as i32) else {
        return std::ptr::null_mut();
    };
    if env.set_int_array_region(&array, 0, &matches).is_err() {
        return std::ptr::null_mut();
    }
    array.into_raw()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn titles_and_artists() {
        assert_eq!(
            filter("Órbita Azul Luna Norte\nPulso Sol Sur", "norte orbita"),
            [0]
        );
        assert_eq!(filter("a\nb", ""), [0, 1]);
    }
    #[test]
    fn authenticated_library_only() {
        assert!(catalog(r#"{"songs":[],"server":false}"#).is_none());
        assert_eq!(
            catalog(r#"{"songs":[{"id":"../"}],"server":true}"#).unwrap(),
            "[]"
        );
    }
}
