from pathlib import Path
import math,markdown,json,sys,re
p=Path('public')
d=p/'descargas'
deb='/descargas/'+next(d.glob('*modos2*.deb')).name
repo='https://github.com/GaryQuinn08/Surco-Beta-7.1'
star=f'<a class="btn" href="{repo}"><span>☆</span> Estrella en GitHub ↗</a>' if '--github' in sys.argv else '<a class="btn" href="#comunidad">Comunidad ↓</a>'
head='''<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="theme-color" content="#09090f"><link rel="icon" href="/surco.svg"><link rel="stylesheet" href="/surco.css?v=712"><title>'''
nav='''</title></head><body><nav><a class="brand" href="/"><img src="/surco.svg" width="42" height="42" alt="">Surco <small>Beta 7.1</small></a><div><a href="/#funciones">Funciones</a><a href="/#descargas">Descargas</a><a href="/instalacion.html">Instalación</a><a href="/guia.html">Uso</a></div>'''+star.replace('href="#comunidad"','href="/#comunidad"')+'</nav>'
footer='''<footer><b>Surco Beta · Creado por edgar lopez</b><a href="/privacidad">Política de privacidad</a><a href="mailto:surco-beta-asistencia@googlegroups.com">Asistencia</a><a href="/descargas/LICENSE" download>Licencia MIT</a></footer></body></html>'''
for file,title,url in [('GUIA','Guía de uso','guia'),('LEEME','Instalación y documentación técnica','manual')]:
 t=(d/(file+'.md')).read_text().replace('(GUIA.md)','(/guia.html)').replace('(docs/GUIA.md)','(/guia.html)').replace('(dedicated/MODOS.md)','(/instalacion.html)')
 parts=t.split('\n## ')
 doc='<main class="policy"><small>SURCO BETA 7.1 / LINUX</small><h1>'+title+'</h1><p><a href="/#descargas">Descargas</a> · <a href="/'+('manual' if url=='guia' else 'guia')+'.html">'+('Manual técnico' if url=='guia' else 'Guía de uso')+'</a></p>'
 for i,part in enumerate(parts[1:]):
  label,body=part.split('\n',1)
  doc+=f'<details id="tema-{i+1}"'+(' open' if i==0 else '')+'><summary>'+label+'</summary>'+markdown.markdown(body,extensions=['fenced_code','tables','sane_lists'])+'</details>'
 (p/(url+'.html')).write_text(head+title+' · Surco Beta'+nav+doc+'</main>'+footer)
cards=[('Biblioteca local','Abre tu carpeta de música y explora portadas, álbumes y artistas. Guarda favoritas, ordena la cola y ajusta el ecualizador.','M4 4v16M9 4v16M14 5l6 14'),('Tus servidores','Conecta varias bibliotecas a la vez. Comparte la tuya con invitaciones y decide quién puede escuchar, aportar o descargar.','M3 3h18v7H3zM3 14h18v7H3zM7 6v1M7 17v1'),('Sin conexión','Guarda las canciones que tu servidor te permita descargar. Podrás escucharlas aunque el servidor esté apagado.','M12 3v12m-5-5 5 5 5-5M3 16v5h18v-5'),('YouTube Music','Consulta playlists y Me gusta con el filtro musical. Activa la reproducción automática para seguir con hasta cinco temas relacionados.','M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M10 8l6 4-6 4z'),('Spotify Premium','Reproduce con Soloist y Spotify Connect. Vincula tu biblioteca con tu Client ID para buscar canciones, editar playlists y ver tu historial.','M3 9v6M7 6v12M12 2v20M17 6v12M21 9v6'),('Jam para dos','Invita a otra persona con Surco a una cola compartida por internet o en red local. Ambos pueden aportar archivos. Las Jams oficiales de Spotify se inician en Spotify.','M10 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M1 21v-3a5 5 0 0 1 10 0v3M15 4a4 4 0 0 1 0 8M16 14q6 0 6 7')]
grid=''.join(f'<article><svg viewBox="0 0 24 24" aria-hidden="true"><path d="{path}"/></svg><h3>{a}</h3><p>{b}</p></article>' for a,b,path in cards)
wave='<svg class="wave" viewBox="0 0 700 320" aria-hidden="true"><defs><linearGradient id="beam"><stop stop-color="#9561ff" stop-opacity="0"/><stop offset=".35" stop-color="#c597ff"/><stop offset=".55" stop-color="#fff"/><stop offset=".78" stop-color="#ff94cf"/><stop offset="1" stop-color="#ff749c" stop-opacity="0"/></linearGradient></defs>'
for n in range(36):
 points=' '.join(f'{x},{160+math.sin(x/700*math.pi)**2*(94*math.sin(x/72+n*.065)+39*math.sin(x/26-n*.09)+n-18):.1f}' for x in range(0,701,5))
 wave+=f'<polyline points="{points}" stroke="url(#beam)" fill="none" opacity=".64"/>'
(p/'onda.svg').write_text(wave+'</svg>')
from instalacion import generate
downloads=generate(p,head,nav,footer,deb)
cta='<a class="btn primary" href="#descargas">↓ &nbsp; Elegir descarga</a>'
community='Abre el repositorio y pulsa <b>Star</b> para apoyar a Surco. Consulta el código, la documentación y las versiones publicadas en GitHub.' if '--github' in sys.argv else 'Puedes enviar sugerencias o reportar problemas al grupo de asistencia.'
(p/'index.html').write_text(head+'Surco Beta 7.1 · Reproductor de música para Linux'+nav+f'''
<main><header><div class="intro"><small><i></i> EDICIÓN COMUNIDAD &nbsp; / &nbsp; 7.1</small><h1>Tu música.<br><em>Tu espacio.</em></h1><p>Escucha tus archivos, Spotify y YouTube Music en Linux. O convierte tu PC o un Android en tu propio servidor de música.</p><div class="actions">{cta}<a href="/instalacion.html" class="btn">Cómo instalar ↗</a></div><div class="meta">Linux &nbsp; · &nbsp; Windows Server &nbsp; · &nbsp; Termux</div></div>
<div class="art" aria-hidden="true"><div class="disc"><div class="label">SURCO<b>●</b>07 / 01</div></div><img src="/onda.svg" alt=""></div></header>
{downloads}
<details><summary>¿Necesito iniciar sesión con Google?</summary><p>Es opcional. En YouTube Music → Cuenta, elige Iniciar sesión con Google. La edición Comunidad ya incluye la configuración. Surco solicita acceso de solo lectura a YouTube para consultar tus playlists y Me gusta e identificar canciones. El filtro puede omitir temas o clasificar mal algún video. La verificación de Google sigue pendiente y el acceso a nuevas cuentas puede estar limitado.</p><a href="/privacidad">Consulta la política de privacidad y cómo desvincular tu cuenta.</a></details>
<details><summary>¿Qué necesito para Spotify?</summary><p>Para escuchar necesitas Premium y tu clave personal de Soloist. Para gestionar la biblioteca necesitas además el Client ID de tu aplicación de Spotify Web API. Consulta los pasos en la <a href="/guia.html">guía</a>.</p></details>
<details><summary>¿Cómo compruebo la descarga?</summary><p>Guarda el instalador y SHA256SUMS en la misma carpeta. Abre una terminal allí y ejecuta <code>sha256sum --ignore-missing -c SHA256SUMS</code>. Comprueba que el instalador figura como correcto antes de abrirlo.</p></details></section>
<section id="funciones"><small>02 &nbsp; / &nbsp; FUNCIONES</small><h2>Elige de dónde suena.</h2><div class="grid">{grid}</div></section>
<section id="comunidad"><small>03 &nbsp; / &nbsp; COMUNIDAD</small><h2>Haz que Surco crezca.</h2><p>{community}</p><div class="actions">{star if '--github' in sys.argv else ''}<a class="btn" href="mailto:surco-beta-asistencia@googlegroups.com">Enviar comentarios ↗</a></div></section></main>'''+footer)
f=Path('firebase.json')
cfg=json.loads(f.read_text())
cfg['hosting']['headers']=cfg['hosting']['headers'][:1]+[{'source':'/descargas/**','headers':[{'key':'Content-Disposition','value':'attachment'}]}]
f.write_text(json.dumps(cfg,indent=2))
