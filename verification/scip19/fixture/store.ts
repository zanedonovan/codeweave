export interface Readable { read(v: number): number }
export class Store implements Readable {
  read(v: number): number { return v ? this.read(v - 1) : 1; }
  café(): string { return "café"; }
}
export class Peer implements Readable {
  read(v: number): number { return v + 2; }
}
export type Port = Store | Peer;
export const checksum = (v: number): number => v + 3;
