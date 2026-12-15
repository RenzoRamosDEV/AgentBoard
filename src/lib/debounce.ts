/** Llama a `fn` con el último valor `ms` milisegundos después de la última llamada. */
export function debounce<T>(fn: (value: T) => void, ms: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: { value: T } | null = null;
  const run = () => {
    timer = undefined;
    if (!pending) return;
    const { value } = pending;
    pending = null;
    fn(value);
  };
  const call = (value: T) => {
    pending = { value };
    clearTimeout(timer);
    timer = setTimeout(run, ms);
  };
  call.cancel = () => {
    clearTimeout(timer);
    pending = null;
  };
  call.flush = () => {
    clearTimeout(timer);
    run();
  };
  return call;
}
