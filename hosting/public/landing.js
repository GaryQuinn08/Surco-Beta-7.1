'use strict';
(() => {
  const demos = {
    all: ['Distintos lugares. Una biblioteca.', 'Tu PC + Termux + los servidores de tus amigos'],
    servers: ['Tu colección, estés donde estés.', 'Conecta varias bibliotecas y encuentra todo en Surco'],
    offline: ['Sin señal. Con tus favoritas.', 'Escucha las copias que guardaste con permiso del servidor']
  };
  document.querySelectorAll('[data-demo]').forEach(button => button.addEventListener('click', () => {
    document.querySelectorAll('[data-demo]').forEach(item => item.setAttribute('aria-pressed', String(item === button)));
    const [title, description] = demos[button.dataset.demo];
    document.getElementById('demo-title').textContent = title;
    document.getElementById('demo-description').textContent = description;
  }));
  const modes = {
    mixed: ['EL PUNTO DE ENCUENTRO', 'Escucha. Comparte. Repite.', 'Disfruta tus bibliotecas y las integraciones de escritorio mientras compartes una carpeta con tus invitados. Disponible en Linux y Windows.', '#descargas', 'Elegir mi descarga'],
    server: ['TU MÚSICA, DISPONIBLE', 'Un equipo. Muchas escuchas.', 'Dedica una PC, un servidor Linux sin interfaz, Windows Server o un Android con Termux a compartir tu colección. Crea tus credenciales y mantén el equipo conectado.', 'https://github.com/GaryQuinn08/Surco-Beta-7.1/blob/main/dedicated/MODOS.md', 'Preparar mi servidor'],
    receiver: ['SOLO TÚ Y TU MÚSICA', 'Conecta y disfruta.', 'Accede a tus servidores y guarda las descargas autorizadas sin compartir carpetas. En el escritorio también tienes las integraciones; Android se centra en archivos locales y servidores.', '#descargas', 'Elegir mi dispositivo']
  };
  document.querySelectorAll('[data-mode]').forEach(button => button.addEventListener('click', () => {
    document.querySelectorAll('[data-mode]').forEach(item => item.setAttribute('aria-pressed', String(item === button)));
    const [tag, title, copy, href, label] = modes[button.dataset.mode];
    document.getElementById('mode-tag').textContent = tag;
    document.getElementById('mode-title').textContent = title;
    document.getElementById('mode-copy').textContent = copy;
    const link = document.getElementById('mode-link');
    link.href = href;
    link.replaceChildren(document.createTextNode(label + ' '));
    const arrow = document.createElement('span'); arrow.textContent = '↗'; link.appendChild(arrow);
  }));
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const motion = document.getElementById('motion-toggle');
  function setPaused(paused) {
    document.body.classList.toggle('paused', paused);
    motion.setAttribute('aria-pressed', String(paused));
    motion.textContent = paused ? 'Activar movimiento ↻' : 'Pausar movimiento Ⅱ';
  }
  motion.hidden = reduced.matches;
  setPaused(reduced.matches);
  reduced.addEventListener('change', event => { motion.hidden = event.matches; setPaused(event.matches); });
  motion.addEventListener('click', () => setPaused(!document.body.classList.contains('paused')));
  if ('IntersectionObserver' in window && !reduced.matches) {
    const observer = new IntersectionObserver(entries => entries.forEach(entry => {
      if (entry.isIntersecting) { entry.target.classList.remove('pending'); observer.unobserve(entry.target); }
    }), { threshold: 0.08 });
    document.querySelectorAll('.feature,.platform,.download-card,.community').forEach(item => {
      item.classList.add('reveal', 'pending'); observer.observe(item);
    });
  }
})();
