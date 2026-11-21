import type { Snapshot } from './models';
import { day } from './display.ts';
import type { CollectedRecord } from './companion-state';

export type SearchScope = 'todos' | 'archive' | 'matters' | 'matterNames' | 'trash';
export type SearchSource = 'todo' | 'archive' | 'matter' | 'session' | 'trash' | 'records';
export interface SearchResult {
  key: string;
  source: SearchSource;
  id: string;
  title: string;
  text: string;
  matterId?: string;
  sessionId?: string;
  date?: string;
}
export function searchRecords(
  records: CollectedRecord[],
  query: string,
  deleted = false,
): SearchResult[] {
  const needle = query.trim().toLocaleLowerCase();
  return records
    .filter(
      (row) =>
        (row.deletedAt !== null) === deleted && row.text.toLocaleLowerCase().includes(needle),
    )
    .sort((a, b) => b.createdAt - a.createdAt || a.id.localeCompare(b.id))
    .map((row) => ({
      key: `records:${row.id}`,
      source: 'records' as const,
      id: row.id,
      title: row.text.split('\n')[0].slice(0, 80),
      text: row.text,
      date: day(row.createdAt),
    }));
}
export function searchLocal(
  snapshot: Snapshot,
  query: string,
  scope: SearchScope,
  includeTrash = false,
): SearchResult[] {
  const needle = query.trim().toLocaleLowerCase();
  if (!needle) return [];
  const results: SearchResult[] = [];
  const matches = (text: string) => text.toLocaleLowerCase().includes(needle);
  const addTodo = (todo: Snapshot['todos']['todos'][number], archive: boolean) => {
    if (!matches(todo.text) && !matches(todo.notes)) return;
    const source = todo.deletedAt ? 'trash' : archive ? 'archive' : 'todo';
    results.push({
      key: `${source}:${todo.id}`,
      source,
      id: todo.id,
      title: todo.text,
      text: todo.notes,
    });
  };
  if (scope === 'todos' || scope === 'archive') {
    const rows =
      scope === 'archive'
        ? [
            ...new Map(
              [...snapshot.todos.archive, ...snapshot.todos.todos.filter((todo) => todo.done)].map(
                (todo) => [todo.id, todo],
              ),
            ).values(),
          ]
        : snapshot.todos.todos;
    for (const todo of rows) if (!todo.deletedAt) addTodo(todo, scope === 'archive');
  }
  if (scope === 'matters' || scope === 'matterNames') {
    for (const matter of snapshot.tracking.activities) {
      if (matches(matter.name))
        results.push({
          key: `matter:${matter.id}`,
          source: 'matter',
          id: matter.id,
          matterId: matter.id,
          title: matter.name,
          text: '',
        });
      if (scope !== 'matterNames')
        for (const session of matter.sessions)
          if (matches(session.progress))
            results.push({
              key: `session:${matter.id}:${session.id}`,
              source: 'session',
              id: session.id,
              matterId: matter.id,
              sessionId: session.id,
              title: matter.name,
              text: session.progress,
              date: day(Date.parse(session.startTime)),
            });
    }
  }
  if (scope === 'trash' || includeTrash) {
    for (const todo of [...snapshot.todos.todos, ...snapshot.todos.archive])
      if (todo.deletedAt) addTodo(todo, false);
    for (const entry of snapshot.tracking.trash) {
      const text = (entry.session ? [entry.session] : entry.activity.sessions)
        .map((session) => session.progress)
        .join('\n');
      if (matches(entry.activity.name) || matches(text))
        results.push({
          key: `trash:${entry.id}`,
          source: 'trash',
          id: entry.id,
          title: entry.activity.name,
          text,
          matterId: entry.activity.id,
          sessionId: entry.session?.id,
        });
    }
  }
  return results;
}
