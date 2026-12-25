from pathlib import Path
import markdown
from instalacion import generate, REPO
root=Path(__file__).resolve().parent.parent
p=root/'hosting'/'public'
repo=REPO
star=f'<a class="btn" href="{repo}"><span>☆</span> Estrella en GitHub ↗</a>'
head='''<!doctype html><html lang="es"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="theme-color" content="#09090f"><link rel="icon" href="/surco.svg"><link rel="stylesheet" href="/surco.css?v=712"><title>'''
nav='''</title></head><body><nav><a class="brand" href="/"><img src="/surco.svg" width="42" height="42" alt="">Surco <small>Beta 7.1</small></a><div><a href="/#funciones">Funciones</a><a href="/#descargas">Descargas</a><a href="/instalacion.html">Instalación</a><a href="/guia.html">Uso</a></div>'''+star+'</nav>'
footer='''<footer><b>Surco Beta · Creado por edgar lopez</b><a href="/privacidad">Política de privacidad</a><a href="mailto:surco-beta-asistencia@googlegroups.com">Asistencia</a><a href="https://github.com/GaryQuinn08/Surco-Beta-7.1/blob/main/LICENSE">Licencia MIT</a></footer></body></html>'''
for file,title,url in [('docs/GUIA.md','Guía de uso','guia'),('README.md','Instalación y documentación técnica','manual')]:
 t=(root/file).read_text(encoding='utf-8').replace('(GUIA.md)','(/guia.html)').replace('(docs/GUIA.md)','(/guia.html)').replace('(dedicated/MODOS.md)','(/instalacion.html)').replace('(android/README.md)',f'({repo}/blob/main/android/README.md)').replace('(LICENSE)',f'({repo}/blob/main/LICENSE)')
 parts=t.split('\n## ')
 doc='<main class="policy"><small>SURCO BETA 7.1</small><h1>'+title+'</h1><p><a href="/#descargas">Descargas</a> · <a href="/'+('manual' if url=='guia' else 'guia')+'.html">'+('Manual técnico' if url=='guia' else 'Guía de uso')+'</a></p>'
 for i,part in enumerate(parts[1:]):
  label,body=part.split('\n',1)
  doc+=f'<details id="tema-{i+1}"'+(' open' if i==0 else '')+'><summary>'+label+'</summary>'+markdown.markdown(body,extensions=['fenced_code','tables','sane_lists'])+'</details>'
 (p/(url+'.html')).write_text(head+title+' · Surco Beta'+nav+doc+'</main>'+footer)
# La portada moderna se mantiene como HTML/CSS/JS independiente.
# Este generador solo actualiza las guías a partir de las fuentes.
generate(p, head, nav, footer)
