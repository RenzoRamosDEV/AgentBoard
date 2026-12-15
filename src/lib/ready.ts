/** Llama a `done` cuando el primer fotograma ya está en pantalla (dos `requestAnimationFrame`). */
export function afterFirstPaint(raf: (cb: () => void) => unknown, done: () => void) {
  raf(() => raf(done));
}
