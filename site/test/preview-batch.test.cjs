const test = require('node:test')
const assert = require('node:assert/strict')
const { createPreview } = require('../src/preview-host')
function setup() {
  let sequence=0
  return createPreview({now:()=>Date.parse('2026-11-21T08:20:00Z'),newId:()=>`batch-${++sequence}`})
}
test('preview session deletion and restoration preserve exact identities and reject stale requests',()=>{
  const preview=setup(), original=preview.snapshot()
  const matter=original.tracking.activities.find(row=>row.sessions.length)
  const session=matter.sessions[0]
  const deleted=preview.command('tracking',{type:'delete-session',payload:{activityId:matter.id,sessionId:session.id}})
  assert.equal(deleted.ok,true)
  const entry=deleted.state.tracking.trash.find(row=>row.session?.id===session.id)
  assert.ok(entry)
  assert.equal(preview.command('tracking',{type:'delete-session',payload:{activityId:matter.id,sessionId:session.id}}).ok,false)
  const restored=preview.command('tracking',{type:'restore-trash',payload:{id:entry.id}})
  assert.equal(restored.ok,true)
  assert.equal(restored.state.tracking.activities.find(row=>row.id===matter.id).sessions.filter(row=>row.id===session.id).length,1)
  assert.equal(preview.command('tracking',{type:'restore-trash',payload:{id:entry.id}}).ok,false)
})
test('preview permanent deletion removes only identified trash and refuses active or missing todos',()=>{
  const preview=setup(), original=preview.snapshot()
  const [todo,other]=original.todos.todos
  assert.equal(preview.command('todos',{type:'delete',payload:{id:todo.id}}).ok,false)
  assert.equal(preview.command('todos',{type:'trash',payload:{id:todo.id}}).ok,true)
  assert.equal(preview.command('todos',{type:'delete',payload:{id:todo.id}}).ok,true)
  assert.equal(preview.command('todos',{type:'delete',payload:{id:todo.id}}).ok,false)
  assert.ok(preview.snapshot().todos.todos.some(row=>row.id===other.id))
  const matter=original.tracking.activities[0]
  assert.equal(preview.command('tracking',{type:'remove',payload:{id:matter.id}}).ok,true)
  const entry=preview.snapshot().tracking.trash[0]
  assert.equal(preview.command('tracking',{type:'delete-trash',payload:{id:entry.id}}).ok,true)
  assert.equal(preview.command('tracking',{type:'delete-trash',payload:{id:entry.id}}).ok,false)
  assert.equal(preview.command('tracking',{type:'unsupported',payload:{}}).ok,false)
})
test('preview refuses unsupported recurring todo purge before changing data',()=>{
  const preview=setup()
  const todo=preview.snapshot().todos.todos.find(row=>row.recurrence)
  preview.command('todos',{type:'trash',payload:{id:todo.id}})
  const before=preview.snapshot()
  const reply=preview.command('todos',{type:'delete',payload:{id:todo.id}})
  assert.equal(reply.ok,false)
  assert.match(reply.error.message,/重复待办.*桌面版/)
  assert.deepEqual(preview.snapshot(),before)
})
