import type { Owner, Resource, Snapshot, Todo } from './models';

export interface OwnedResource {
  owner: Owner;
  resource: Resource;
}
export function linkedSource(snapshot: Snapshot | undefined, owner: Owner): Todo | undefined {
  if (!snapshot || snapshot.tracking.version < 3 || owner.kind !== 'matter') return;
  const matter = snapshot.tracking.activities.find((row) => row.id === owner.id);
  return [...snapshot.todos.todos, ...snapshot.todos.archive].find(
    (row) => row.id === matter?.todoId && !row.deletedAt,
  );
}
export function resourceIdentity(resource: Resource): string {
  let target = resource.target;
  if (resource.kind === 'web') {
    try {
      target = new URL(target).href;
    } catch {
      // Invalid legacy targets retain their exact identity until explicitly repaired.
    }
  } else target = target.replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
  return `${resource.kind}:${target}`;
}
export function effectiveResources(
  snapshot: Snapshot | undefined,
  owner: Owner,
  local: Resource[] = [],
): OwnedResource[] {
  const source = linkedSource(snapshot, owner);
  const rows: OwnedResource[] = local.map((resource) => ({ owner, resource }));
  if (source)
    rows.push(
      ...(source.resources || []).map((resource) => ({
        owner: { kind: 'todo' as const, id: source.id },
        resource,
      })),
    );
  const seen = new Set<string>();
  return rows.filter(({ resource }) => {
    const key = resourceIdentity(resource);
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}
export function resourceWriteOwner(
  snapshot: Snapshot | undefined,
  requested: Owner,
  type: string,
): Owner {
  const source = type === 'attach' ? linkedSource(snapshot, requested) : undefined;
  return source ? { kind: 'todo', id: source.id } : requested;
}
