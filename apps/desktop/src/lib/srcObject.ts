/** `<video use:srcObject={akış}>`: canlı bir MediaStream'i video öğesine bağlar, öğe gidince bırakır. */
export function srcObject(node: HTMLVideoElement, stream: MediaStream | null) {
  const set = (s: MediaStream | null) => {
    if (node.srcObject !== s) node.srcObject = s;
    if (s) node.play().catch(() => {});
  };
  set(stream);
  return {
    update: set,
    destroy() {
      node.srcObject = null;
    },
  };
}
