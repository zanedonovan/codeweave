export type Header = { value: string }
export function build(rows: unknown) {
  const shape = {
    metadata: rows as unknown as import("./types").Header[],
  };
  return validate(shape.metadata);
}
export function other() { return stable(); }
