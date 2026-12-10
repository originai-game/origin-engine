// What a rendered frame's cull kept, by entity name: `dump_drawn`'s answer.
export interface DrawnDump {
  readonly tick: number;
  readonly entities: readonly { readonly name: string; readonly reason: string }[];
}

/** Why the named entity is drawn or not in the dumped frame ("drawn", "outside_view", "no_cull", …; "absent" if not listed). */
export function reasonOf(dump: DrawnDump, name: string): string {
  return dump.entities.find((e) => e.name === name)?.reason ?? "absent";
}
