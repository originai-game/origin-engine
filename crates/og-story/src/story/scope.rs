use super::*;

/// What an expression reads: a conversation's variables, then the story's.
pub(crate) struct ConvScope<'a> {
    pub story: &'a Story,
    pub rng: Cell<Rng>,
    pub lib: &'a Library,
    pub dialogue: Option<&'a str>,
    pub locals: Option<&'a BTreeMap<String, Val>>,
    /// The world, where it is at hand (a bark's `when`, an objective's
    /// `where`), and the entity `self.` names.
    pub world: Option<(Read<'a>, Option<u64>)>,
}

/// Reads the world for an expression: `(entity, "Health.hp")` a component
/// field of an entity, `(None, "Game.alarm")` a resource field or, while
/// an event is counted, `(None, "event.kind")` its field.
pub type Read<'a> = &'a dyn Fn(Option<u64>, &str) -> Option<Val>;

/// Pure read-only evaluation scope: reads story/conversation variables and
/// evaluates pure expressions without access to `Story::rng` (rejects
/// `random`/`dice` so UI/probe queries can never perturb simulation RNG).
pub(crate) struct ReadOnlyScope<'a> {
    pub story: &'a Story,
    pub lib: &'a Library,
    pub dialogue: Option<&'a str>,
    pub locals: Option<&'a BTreeMap<String, Val>>,
}

impl Scope for ReadOnlyScope<'_> {
    fn once(&self, id: &str) -> bool {
        self.dialogue
            .is_some_and(|d| self.story.once.contains(&format!("{d}.{id}")))
    }

    fn invoke(&self, name: &str, args: &[Val]) -> Result<Val, String> {
        if matches!(
            name,
            "random" | "random_range" | "random_range_float" | "dice"
        ) {
            return Err(format!(
                "{name} cannot be called in a read-only story query"
            ));
        }
        invoke_read_only(self, self.story, self.lib, self.dialogue, name, args)
    }

    fn var(&self, name: &str) -> Option<Val> {
        if name.contains('.') {
            return None;
        }
        if let Some(expr) = self
            .dialogue
            .and_then(|d| self.lib.dialogues.get(d))
            .and_then(|d| d.smart.get(name))
        {
            return expr.eval(self).ok();
        }
        self.locals
            .and_then(|l| l.get(name).cloned())
            .or_else(|| self.story.globals.get(name).cloned())
            .or_else(|| self.lib.default_of(name))
    }

    fn seen(&self, node: &str) -> bool {
        if node.contains('.') {
            self.story.seen.contains(node)
        } else {
            self.dialogue
                .is_some_and(|d| self.story.seen.contains(&format!("{d}.{node}")))
        }
    }

    fn quest_status(&self, quest: &str) -> &'static str {
        self.story.quest(quest).map_or("none", |q| q.status)
    }

    fn quest_stage(&self, quest: &str) -> String {
        self.story
            .quest(quest)
            .map(|q| q.stage.clone())
            .unwrap_or_default()
    }

    fn quest_count(&self, quest: &str, objective: &str) -> f64 {
        self.story
            .quest(quest)
            .and_then(|q| q.counts.get(objective))
            .map_or(0.0, |c| f64::from(*c))
    }
}

fn invoke_read_only(
    scope: &dyn Scope,
    story: &Story,
    lib: &Library,
    dialogue: Option<&str>,
    name: &str,
    args: &[Val],
) -> Result<Val, String> {
    if name == "has_any_content" {
        let [Val::Str(node)] = args else {
            return Err("has_any_content needs a node name".into());
        };
        let d = dialogue
            .and_then(|name| lib.dialogues.get(name))
            .ok_or("no dialogue for has_any_content")?;
        let node = d
            .node(node)
            .ok_or("has_any_content target does not exist")?;
        if let Some(Step::Select(candidates)) = node.steps.first() {
            for (_, condition, _) in candidates {
                if condition
                    .as_ref()
                    .map(|e| e.eval(scope))
                    .transpose()?
                    .is_none_or(|v| v.truthy())
                {
                    return Ok(Val::Bool(true));
                }
            }
            return Ok(Val::Bool(false));
        }
        return Ok(Val::Bool(true));
    }
    if matches!(name, "visited" | "visited_count") {
        let [Val::Str(node)] = args else {
            return Err(format!("{name} needs a node name"));
        };
        let count = dialogue
            .and_then(|d| story.visits.get(&format!("{d}.{node}")))
            .copied()
            .unwrap_or(0);
        return Ok(if name == "visited" {
            Val::Bool(count > 0)
        } else {
            Val::Num(f64::from(count))
        });
    }
    if let Some(d) = dialogue.and_then(|name| lib.dialogues.get(name)) {
        return crate::yarn::functions::invoke(&d.functions, name, args);
    }
    crate::yarn::functions::pure(name, args)?
        .ok_or_else(|| format!("function '{name}' is not registered"))
}

impl Scope for ConvScope<'_> {
    fn once(&self, id: &str) -> bool {
        self.dialogue
            .is_some_and(|d| self.story.once.contains(&format!("{d}.{id}")))
    }
    fn invoke(&self, name: &str, args: &[Val]) -> Result<Val, String> {
        if matches!(
            name,
            "random" | "random_range" | "random_range_float" | "dice"
        ) {
            let mut rng = self.rng.get();
            let value = match (name, args) {
                ("random", []) => rng.next_f64() as f32,
                ("random_range" | "random_range_float", [Val::Num(min), Val::Num(max)]) => {
                    // Both functions in the 3.2.2 release use an integer draw
                    // plus the original floating minimum (Dialogue.cs).
                    let (min, max) = (*min as f32, *max as f32);
                    let width = i64::from(max as i32) - i64::from(min as i32);
                    if width < 0 {
                        return Err("random range maximum precedes minimum".into());
                    }
                    rng.integer(0, width) as f32 + min
                }
                ("dice", [Val::Num(sides)]) if *sides >= 1.0 => {
                    rng.integer(1, *sides as i64) as f32
                }
                _ => return Err(format!("invalid arguments to {name}")),
            };
            self.rng.set(rng);
            return Ok(Val::Num(f64::from(value)));
        }
        invoke_read_only(self, self.story, self.lib, self.dialogue, name, args)
    }

    fn var(&self, name: &str) -> Option<Val> {
        if name.contains('.') {
            let (read, me) = self.world?;
            return match name.strip_prefix("self.") {
                Some(rest) => read(Some(me?), rest),
                None => read(None, name),
            };
        }
        if let Some(expr) = self
            .dialogue
            .and_then(|d| self.lib.dialogues.get(d))
            .and_then(|d| d.smart.get(name))
        {
            return expr.eval(self).ok();
        }
        self.locals
            .and_then(|l| l.get(name).cloned())
            .or_else(|| self.story.globals.get(name).cloned())
            .or_else(|| self.lib.default_of(name))
    }
    fn seen(&self, node: &str) -> bool {
        if node.contains('.') {
            self.story.seen.contains(node)
        } else {
            self.dialogue
                .is_some_and(|d| self.story.seen.contains(&format!("{d}.{node}")))
        }
    }
    fn quest_status(&self, quest: &str) -> &'static str {
        self.story.quest(quest).map_or("none", |q| q.status)
    }
    fn quest_stage(&self, quest: &str) -> String {
        self.story
            .quest(quest)
            .map(|q| q.stage.clone())
            .unwrap_or_default()
    }
    fn quest_count(&self, quest: &str, objective: &str) -> f64 {
        self.story
            .quest(quest)
            .and_then(|q| q.counts.get(objective))
            .map_or(0.0, |c| f64::from(*c))
    }
}
