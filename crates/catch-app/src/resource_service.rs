use super::*;

impl Service {
    pub fn convert_note(
        &mut self,
        record_id: &str,
        expected_companion_revision: u64,
        context: Context<'_>,
    ) -> Result<Snapshot> {
        self.ensure_storage_ready()?;
        if self.tracking.snapshot().version < 3 {
            return Err(Error::validation("转待办需要第二代数据格式"));
        }
        let before = self
            .disk
            .read(catch_core::companion::FILE)
            .map_err(Error::storage)?
            .ok_or_else(|| Error::validation("收集记录文件已不存在"))?;
        let mut companion: catch_core::companion::Document = serde_json::from_slice(&before)
            .map_err(|error| Error::storage(format!("收集记录无法读取，原件已保留：{error}")))?;
        companion.validate().map_err(Error::validation)?;
        let record = companion
            .records
            .iter_mut()
            .find(|record| record.id == record_id)
            .ok_or_else(|| Error::validation("收集记录不存在"))?;
        if record.todo_id.is_some() {
            return Ok(self.snapshot());
        }
        if companion.revision != expected_companion_revision {
            return Err(Error::conflict("收集记录已变化，请刷新后重试"));
        }
        if record.deleted_at.is_some() {
            return Err(Error::validation("请先恢复收集记录"));
        }
        let source = record.text.clone();
        let mut title = String::new();
        for character in source.trim().lines().next().unwrap_or_default().chars() {
            if title.encode_utf16().count() + character.len_utf16() > 80 {
                break;
            }
            title.push(character);
        }
        let notes = if source.encode_utf16().count() <= 2000 {
            source.clone()
        } else {
            format!("来自收集记录 {record_id}；完整原文保留在收集箱。")
        };
        let records = self.todos.snapshot();
        if records
            .todos
            .iter()
            .chain(&records.archive)
            .any(|todo| todo.id == context.new_id)
        {
            return Err(Error::conflict("新待办标识已存在，请重试"));
        }
        let mut candidate = records
            .apply(
                &todos::Command::Create(todos::Fields {
                    text: title,
                    notes,
                    urgent: false,
                    deadline: None,
                }),
                records.revision,
                todos::Context {
                    now: context.now,
                    local_day: context.local_day,
                    new_id: context.new_id,
                },
            )
            .map_err(Error::validation)?;
        let created = candidate
            .todos
            .iter_mut()
            .find(|todo| todo.id == context.new_id)
            .ok_or_else(|| Error::validation("转待办候选缺少新记录"))?;
        created
            .extra
            .insert("sourceNoteId".into(), record_id.into());
        record.todo_id = Some(context.new_id.into());
        record.updated_at = context.now;
        companion.revision = companion
            .revision
            .checked_add(1)
            .ok_or_else(|| Error::validation("收集记录版本超限"))?;
        companion.validate().map_err(Error::validation)?;
        let rules = self
            .todos
            .recurrences()
            .after_todo_change(records, &candidate, context.local_day)
            .map_err(Error::validation)?;
        let activity = self.tracking.snapshot().clone();
        catch_storage::resources::commit_note(
            &mut self.tracking,
            &mut self.todos,
            activity,
            candidate,
            rules,
            catch_storage::resources::NoteUpdate {
                before,
                after: companion,
            },
        )
        .map_err(Error::storage)?;
        Ok(self.snapshot())
    }

    pub fn effective_resources(&self, activity_id: &str) -> Result<Vec<resources::OwnedResource>> {
        let document = self.tracking.snapshot();
        let matter = document
            .activities
            .iter()
            .chain(document.trash.iter().map(|entry| &entry.activity))
            .find(|matter| matter.id == activity_id)
            .ok_or_else(|| Error::validation("事项已不存在"))?;
        Ok(resources::effective(matter, self.todos.snapshot()))
    }

    pub(super) fn resource_command(
        &mut self,
        command: &resources::Command,
        revision: u64,
        context: Context<'_>,
    ) -> Result<()> {
        if self.tracking.snapshot().version < 3 {
            return self.legacy_resource_command(command, revision, context);
        }
        let mut command = command.clone();
        if let resources::Command::Attach {
            owner: resources::Owner::Matter { id },
            kind,
            target,
            title,
        } = &command
        {
            let matter = self
                .tracking
                .snapshot()
                .activities
                .iter()
                .find(|matter| matter.id == *id)
                .ok_or_else(|| Error::validation("事项已不存在"))?;
            if let Some(todo) = self
                .todos
                .snapshot()
                .todos
                .iter()
                .chain(&self.todos.snapshot().archive)
                .find(|todo| Some(&todo.id) == matter.todo_id.as_ref() && todo.deleted_at.is_none())
            {
                command = resources::Command::Attach {
                    owner: resources::Owner::Todo {
                        id: todo.id.clone(),
                    },
                    kind: *kind,
                    target: target.clone(),
                    title: title.clone(),
                };
            }
        }
        let mut activity = self.tracking.snapshot().clone();
        let mut records = self.todos.snapshot().clone();
        match command.owner() {
            resources::Owner::Matter { id } => {
                if revision != activity.revision {
                    return Err(Error::conflict("事项已变化，请核对后重试"));
                }
                let matter = activity
                    .activities
                    .iter_mut()
                    .find(|matter| matter.id == *id)
                    .ok_or_else(|| Error::validation("事项已不存在"))?;
                if matches!(command, resources::Command::DetachTodo { .. }) {
                    if matter.todo_id.is_none() {
                        return Err(Error::validation("事项没有关联待办"));
                    }
                    resources::detach(matter, &records).map_err(Error::validation)?;
                } else {
                    matter.resources = command
                        .apply(&matter.resources, context.new_id)
                        .map_err(Error::validation)?;
                }
                matter.updated_at = tracking::iso(context.now).map_err(Error::validation)?;
                activity.revision = activity
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| Error::validation("事项版本超限"))?;
            }
            resources::Owner::Todo { id } => {
                if matches!(
                    command,
                    resources::Command::AttachLocal { .. } | resources::Command::DetachTodo { .. }
                ) {
                    return Err(Error::validation("仅事项操作需要事项身份"));
                }
                if revision != records.revision {
                    return Err(Error::conflict("共享资料的待办已变化，请刷新后重试"));
                }
                let todo = records
                    .todos
                    .iter_mut()
                    .chain(&mut records.archive)
                    .find(|todo| todo.id == *id && todo.deleted_at.is_none())
                    .ok_or_else(|| Error::validation("待办已不存在或已删除"))?;
                todo.resources = command
                    .apply(&todo.resources, context.new_id)
                    .map_err(Error::validation)?;
                records.revision = records
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| Error::validation("待办版本超限"))?;
            }
        }
        let rules = self.todos.recurrences().clone();
        catch_storage::resources::commit(
            &mut self.tracking,
            &mut self.todos,
            activity,
            records,
            rules,
        )
        .map_err(Error::storage)
    }

    fn legacy_resource_command(
        &mut self,
        command: &resources::Command,
        revision: u64,
        context: Context<'_>,
    ) -> Result<()> {
        if matches!(
            command,
            resources::Command::AttachLocal { .. } | resources::Command::DetachTodo { .. }
        ) {
            return Err(Error::validation("此操作需要第二代数据格式"));
        }
        let current = self.resources(command.owner())?;
        let next = command
            .apply(current, context.new_id)
            .map_err(Error::validation)?;
        match command.owner() {
            resources::Owner::Matter { id } => {
                if revision != self.tracking.snapshot().revision {
                    return Err(Error::conflict("事项已变化，请核对后重试"));
                }
                self.tracking
                    .command(
                        &tracking::Command::SetResources {
                            id: id.clone(),
                            resources: next,
                        },
                        revision,
                        tracking::Context {
                            now: context.now,
                            new_id: context.new_id,
                        },
                    )
                    .map(|_| ())
                    .map_err(Error::storage)
            }
            resources::Owner::Todo { id } => {
                if revision != self.todos.snapshot().revision {
                    return Err(Error::conflict("待办已变化，请核对后重试"));
                }
                self.todos
                    .command(
                        &todos::Command::SetResources {
                            id: id.clone(),
                            resources: next,
                        },
                        revision,
                        todos::Context {
                            now: context.now,
                            local_day: context.local_day,
                            new_id: context.new_id,
                        },
                    )
                    .map(|_| ())
                    .map_err(Error::storage)
            }
        }
    }

    /// Detach against the pre-change source so deletion cannot erase references.
    pub(super) fn preserve_removed_todo_resources(
        &mut self,
        candidate: &todos::Document,
        context: Context<'_>,
    ) -> Result<bool> {
        if self.tracking.snapshot().version < 3 {
            return Ok(false);
        }
        let before = self.todos.snapshot();
        let mut activity = self.tracking.snapshot().clone();
        let mut changed = false;
        for matter in activity
            .activities
            .iter_mut()
            .chain(activity.trash.iter_mut().map(|entry| &mut entry.activity))
        {
            let Some(id) = matter.todo_id.as_ref() else {
                continue;
            };
            let existed = before
                .todos
                .iter()
                .chain(&before.archive)
                .any(|todo| todo.id == *id && todo.deleted_at.is_none());
            let retained = candidate
                .todos
                .iter()
                .chain(&candidate.archive)
                .any(|todo| todo.id == *id && todo.deleted_at.is_none());
            if existed && !retained {
                resources::detach(matter, before).map_err(Error::validation)?;
                matter.updated_at = tracking::iso(context.now).map_err(Error::validation)?;
                changed = true;
            }
        }
        if !changed {
            return Ok(false);
        }
        activity.revision = activity
            .revision
            .checked_add(1)
            .ok_or_else(|| Error::validation("事项版本超限"))?;
        let rules = self
            .todos
            .recurrences()
            .after_todo_change(before, candidate, context.local_day)
            .map_err(Error::validation)?;
        catch_storage::resources::commit(
            &mut self.tracking,
            &mut self.todos,
            activity,
            candidate.clone(),
            rules,
        )
        .map_err(Error::storage)?;
        Ok(true)
    }
}
