//! The semantic UI: the probe's `ui` (the accessibility tree with roles,
//! names, values, states and what each node takes) and `ui_act` (an action
//! on a node named by role and name), and the command channel's `ui` step.
//!
//! Every action is injected input of the kinds a screen reader already
//! sends (`a11y` requests, typed text, the wheel), so it replays, is
//! recorded in the timeline and acts the same on every host. It applies at
//! the start of the next frame: `advance` then `ui` reads what it did.
//!
//! ```text
//! selector := part (" > " part)*      each part inside the one before it
//! part     := "#" id                  a primitive's root by its `id`
//!           | "@" ref                 a node by its ref, as `ui` lists it
//!           | role "/" name           `button/Resume`, `slider/Music volume`
//!           | role                    the only node with that role
//!           | "/" name                any role
//! ```
//!
//! A name matches exactly (ignoring case) first, else as the one node
//! whose name contains it; none or several is a refusal that lists the
//! candidates with their refs.

use super::*;
use crate::hooks::SemanticNode;

/// The roles `select` picks among inside its target.
const OPTION_ROLES: &[&str] = &[
    "option",
    "tab",
    "radio",
    "menuitem",
    "menuitemradio",
    "menuitemcheckbox",
    "treeitem",
    "gridcell",
];

/// The roles a text field has (`type`, and `set` without an agent action).
const TEXT_ROLES: &[&str] = &["textbox", "searchbox", "combobox"];

/// The verbs `ui_act` takes.
pub(crate) const VERBS: &[&str] = &[
    "focus",
    "activate",
    "release",
    "increment",
    "decrement",
    "set",
    "type",
    "select",
    "expand",
    "collapse",
    "scroll",
    "drag",
    "act",
];

/// One `ui_act` (IDL `probe.UiActRequest`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiAct {
    pub target: String,
    pub action: String,
    /// `set`'s value, `type`'s text, `select`'s option, `scroll`'s
    /// direction, `act`'s argument.
    pub value: String,
    /// `act`'s agent action.
    pub name: String,
    /// `drag`'s drop target, a selector.
    pub to: String,
}

impl UiAct {
    /// The action when a request leaves it out (IDL `UiActRequest.action`).
    pub const DEFAULT_ACTION: &'static str = "focus";

    /// Converts typed [`crate::protocol::UiActParams`] directly into [`UiAct`] without JSON round-tripping.
    #[cfg(not(feature = "publish"))]
    pub fn from_params(p: &crate::protocol::UiActParams) -> Result<UiAct, String> {
        if p.target.trim().is_empty() {
            return Err("target must be a selector: a non-empty string".to_owned());
        }
        let action = match p.action.as_deref() {
            None | Some("") => Self::DEFAULT_ACTION.to_owned(),
            Some(a) => a.to_owned(),
        };
        let value = match p.value.as_ref() {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(v @ (Value::Number(_) | Value::Bool(_))) => v.to_string(),
            Some(_) => return Err("value must be a string".to_owned()),
        };
        Ok(UiAct {
            target: p.target.clone(),
            action,
            value,
            name: p.name.clone().unwrap_or_default(),
            to: p.to.clone().unwrap_or_default(),
        })
    }

    /// A `ui_act` request's JSON, as the rpc member and the run op take it:
    /// `target` a non-empty string, `action` a string defaulting to `focus`,
    /// `value`, `name` and `to` text (a number or a bool is its words).
    pub fn from_json(p: &Value) -> Result<UiAct, String> {
        let text = |k: &str| -> Result<String, String> {
            match p.get(k) {
                None | Some(Value::Null) => Ok(String::new()),
                Some(Value::String(s)) => Ok(s.clone()),
                // A number or a bool is its words (`set` 40, true).
                Some(v @ (Value::Number(_) | Value::Bool(_))) if k != "target" && k != "action" => {
                    Ok(v.to_string())
                }
                Some(_) => Err(format!("{k} must be a string")),
            }
        };
        let target = text("target")?;
        if target.trim().is_empty() {
            return Err("target must be a selector: a non-empty string".to_owned());
        }
        let action = text("action")?;
        Ok(UiAct {
            target,
            action: if action.is_empty() {
                Self::DEFAULT_ACTION.to_owned()
            } else {
                action
            },
            value: text("value")?,
            name: text("name")?,
            to: text("to")?,
        })
    }
}

/// Why a selector or an act was refused, with the nodes it could mean.
pub(crate) struct Refusal {
    pub error: String,
    pub candidates: Vec<Value>,
}

impl Refusal {
    fn new(error: impl Into<String>) -> Refusal {
        Refusal {
            error: error.into(),
            candidates: Vec::new(),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut v = json!({"ok": false, "error": self.error});
        if !self.candidates.is_empty() {
            v["candidates"] = json!(self.candidates);
        }
        v
    }
}

/// The tree with its parents indexed.
pub(crate) struct Semantic {
    pub nodes: Vec<SemanticNode>,
    at: BTreeMap<String, usize>,
}

impl Semantic {
    pub fn new(nodes: Vec<SemanticNode>) -> Semantic {
        let at = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.r#ref.clone(), i))
            .collect();
        Semantic { nodes, at }
    }

    fn parent(&self, i: usize) -> Option<usize> {
        self.at.get(&self.nodes[i].parent).copied()
    }

    /// Whether node `i` is `of` or inside it.
    fn within(&self, mut i: usize, of: usize) -> bool {
        loop {
            if i == of {
                return true;
            }
            match self.parent(i) {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    /// The agent actions node `i` reaches: its own and its ancestors', as
    /// the UI routes an agent request to the nearest node that lists it.
    fn agent(&self, i: usize) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let mut at = Some(i);
        while let Some(k) = at {
            for a in &self.nodes[k].agent {
                if !out.contains(&a.as_str()) {
                    out.push(a);
                }
            }
            at = self.parent(k);
        }
        out
    }

    /// The verbs node `i` takes.
    fn verbs(&self, i: usize) -> Vec<&'static str> {
        let n = &self.nodes[i];
        let agent = self.agent(i);
        let has = |s: &str| n.states.iter().any(|x| x == s);
        if has("disabled") {
            return Vec::new();
        }
        let text = TEXT_ROLES.contains(&n.role.as_str());
        let options =
            self.nodes.iter().enumerate().any(|(k, o)| {
                k != i && OPTION_ROLES.contains(&o.role.as_str()) && self.within(k, i)
            });
        VERBS
            .iter()
            .copied()
            .filter(|v| match *v {
                "focus" | "activate" | "increment" | "decrement" => n.reader.iter().any(|r| r == v),
                "release" => n.hold.is_some(),
                "set" => !has("readonly") && (agent.contains(&"set") || text),
                "type" => !has("readonly") && text,
                "select" => options || agent.contains(&"select"),
                "expand" | "collapse" => agent.contains(v) || has("expanded") || has("collapsed"),
                "scroll" => n.role == "scrollview" || n.role == "group" || n.role == "list",
                "drag" => n.draggable,
                "act" => !agent.is_empty(),
                _ => false,
            })
            .collect()
    }

    pub fn node_json(&self, i: usize) -> Value {
        let n = &self.nodes[i];
        let mut v = json!({
            "ref": n.r#ref,
            "parent": n.parent,
            "role": n.role,
            "name": n.name,
            "value": n.value,
            "states": n.states,
            "actions": self.verbs(i),
            "rect": {"x": n.rect[0], "y": n.rect[1], "width": n.rect[2], "height": n.rect[3]},
        });
        if !n.id.is_empty() {
            v["id"] = json!(n.id);
        }
        if !n.agent.is_empty() {
            v["agent"] = json!(n.agent);
        }
        if let Some(hold) = &n.hold {
            v["hold"] = og_api::wire::ToJson::to_json(hold);
        }
        if n.drop_target {
            v["dropTarget"] = json!(true);
        }
        for (k, x) in ["min", "max", "now"].iter().zip(n.range) {
            if let Some(x) = x {
                v[*k] = json!(x);
            }
        }
        if !n.path.is_empty() {
            v["path"] = json!(n.path);
        }
        v
    }

    fn candidate(&self, i: usize) -> Value {
        let n = &self.nodes[i];
        json!({"ref": n.r#ref, "role": n.role, "name": n.name})
    }

    /// What a step could have meant, for the refusal of one that found nothing.
    fn to_act_on(&self) -> String {
        let nodes: Vec<String> = (0..self.nodes.len())
            .filter(|&i| self.verbs(i).iter().any(|v| *v != "scroll"))
            .take(32)
            .map(|i| {
                let n = &self.nodes[i];
                let id = match n.id.as_str() {
                    "" => String::new(),
                    id => format!(" (#{id})"),
                };
                format!("@{} {}/{}{id}", n.r#ref, n.role, n.name)
            })
            .collect();
        if nodes.is_empty() {
            "; the screen has nothing to act on now".into()
        } else {
            format!("; the screen has {}", nodes.join(", "))
        }
    }

    /// The node `selector` names.
    pub fn resolve(&self, selector: &str) -> Result<usize, Refusal> {
        let parts: Vec<&str> = selector
            .split('>')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        if parts.is_empty() {
            return Err(Refusal::new(
                "an empty selector; write `role/name`, `#id` or `@ref`, scoped with ` > `",
            ));
        }
        let mut scope: Option<usize> = None;
        for part in parts {
            scope = Some(self.part(part, scope).map_err(|mut r| {
                if r.candidates.is_empty() {
                    r.error.push_str(&self.to_act_on());
                }
                r
            })?);
        }
        Ok(scope.expect("a part"))
    }

    /// A labelled field's `id` stands on the group around its text box: what
    /// only the box takes (`focus`, `type`, `set`) goes to the one inside.
    fn field_of(&self, i: usize, action: &str) -> usize {
        if !matches!(action, "focus" | "type" | "set") || self.verbs(i).contains(&action) {
            return i;
        }
        let mut boxes = (0..self.nodes.len()).filter(|&k| {
            k != i && TEXT_ROLES.contains(&self.nodes[k].role.as_str()) && self.within(k, i)
        });
        match (boxes.next(), boxes.next()) {
            (Some(k), None) => k,
            _ => i,
        }
    }

    /// One part of a selector, inside `scope`.
    fn part(&self, part: &str, scope: Option<usize>) -> Result<usize, Refusal> {
        let inside = |i: usize| scope.is_none_or(|s| i != s && self.within(i, s));
        let pool: Vec<usize> = (0..self.nodes.len()).filter(|&i| inside(i)).collect();
        let one = |found: Vec<usize>, what: &str| -> Result<usize, Refusal> {
            match found[..] {
                [i] => Ok(i),
                [] => Err(Refusal::new(format!("no UI node is {what}"))),
                _ => Err(Refusal {
                    error: format!(
                        "{} UI nodes are {what}; scope it with ` > ` or name one by `@ref`",
                        found.len()
                    ),
                    candidates: found.iter().map(|&i| self.candidate(i)).collect(),
                }),
            }
        };
        if let Some(id) = part.strip_prefix('#') {
            return one(
                pool.into_iter()
                    .filter(|&i| self.nodes[i].id == id)
                    .collect(),
                &format!("#{id}"),
            );
        }
        if let Some(r) = part.strip_prefix('@') {
            return one(
                pool.into_iter()
                    .filter(|&i| self.nodes[i].r#ref == r)
                    .collect(),
                &format!("@{r}"),
            );
        }
        let (role, name) = match part.split_once('/') {
            Some((r, n)) => (r.trim(), Some(n.trim())),
            None => (part, None),
        };
        let roled: Vec<usize> = pool
            .into_iter()
            .filter(|&i| role.is_empty() || self.nodes[i].role == role)
            .collect();
        let Some(name) = name else {
            return one(roled, &format!("a {role}"));
        };
        let lower = name.to_lowercase();
        let exact: Vec<usize> = roled
            .iter()
            .copied()
            .filter(|&i| self.nodes[i].name.to_lowercase() == lower)
            .collect();
        if !exact.is_empty() {
            return one(exact, &format!("`{part}`"));
        }
        let near: Vec<usize> = roled
            .iter()
            .copied()
            .filter(|&i| self.nodes[i].name.to_lowercase().contains(&lower))
            .collect();
        one(near, &format!("`{part}`")).map_err(|mut r| {
            if r.candidates.is_empty() {
                // None by name: the nodes of that role are what it could mean.
                r.candidates = roled.iter().take(32).map(|&i| self.candidate(i)).collect();
            }
            r
        })
    }

    /// The events `act` injects on the node it names, its index, and the
    /// node it ends on for `drag`; an empty list does nothing (already so).
    pub fn plan(&self, act: &UiAct) -> Result<(usize, Vec<InjectedInput>), Refusal> {
        if !VERBS.contains(&act.action.as_str()) {
            return Err(Refusal::new(format!(
                "'{}' is not a UI action; one of {}",
                act.action,
                VERBS.join(", ")
            )));
        }
        let i = self.field_of(self.resolve(&act.target)?, &act.action);
        let n = &self.nodes[i];
        let verbs = self.verbs(i);
        let a11y = |action: A11yAct, path: &str| InjectedInput::A11y {
            action,
            path: path.to_owned(),
            name: String::new(),
            value: String::new(),
        };
        let agent = |name: &str, value: &str| InjectedInput::A11y {
            action: A11yAct::Agent,
            path: n.r#ref.clone(),
            name: name.to_owned(),
            value: value.to_owned(),
        };
        let refuse = |why: &str| {
            Err(Refusal::new(format!(
                "{} `{}/{}` {why} (it takes: {})",
                act.action,
                n.role,
                n.name,
                if verbs.is_empty() {
                    "nothing".to_owned()
                } else {
                    verbs.join(", ")
                }
            )))
        };
        if n.states.iter().any(|s| s == "disabled") {
            return refuse("is disabled");
        }
        if matches!(act.action.as_str(), "set" | "type") && n.states.iter().any(|s| s == "readonly")
        {
            return refuse("is read-only");
        }
        let reaches = self.agent(i);
        let events = match act.action.as_str() {
            v @ ("focus" | "activate" | "increment" | "decrement" | "release") => {
                if !verbs.contains(&v) {
                    return refuse("is not something a reader may ask of it");
                }
                let action = A11yAct::from_name(v).expect("a reader action");
                vec![a11y(action, &n.r#ref)]
            }
            "set" if reaches.contains(&"set") || TEXT_ROLES.contains(&n.role.as_str()) => {
                vec![agent("set", &act.value)]
            }
            "set" => return refuse("takes no value: its primitive publishes no `set`"),
            "type" if TEXT_ROLES.contains(&n.role.as_str()) => vec![
                a11y(A11yAct::Focus, &n.r#ref),
                InjectedInput::Text {
                    text: act.value.clone(),
                    composing: false,
                },
            ],
            "type" => return refuse("is not a text field"),
            "select" => {
                if act.value.is_empty() {
                    return Err(Refusal::new(
                        "select names the option: `select:<target>:<option>`",
                    ));
                }
                let options: Vec<usize> = (0..self.nodes.len())
                    .filter(|&k| {
                        k != i
                            && OPTION_ROLES.contains(&self.nodes[k].role.as_str())
                            && self.within(k, i)
                    })
                    .collect();
                let lower = act.value.to_lowercase();
                let named: Vec<usize> = options
                    .iter()
                    .copied()
                    .filter(|&k| self.nodes[k].name.to_lowercase() == lower)
                    .collect();
                match named[..] {
                    [k] => vec![a11y(A11yAct::Activate, &self.nodes[k].r#ref)],
                    [] if reaches.contains(&"select") => vec![agent("select", &act.value)],
                    [] => {
                        return Err(Refusal {
                            error: format!(
                                "`{}/{}` shows no option `{}`",
                                n.role, n.name, act.value
                            ),
                            candidates: options.iter().map(|&k| self.candidate(k)).collect(),
                        });
                    }
                    _ => {
                        return Err(Refusal {
                            error: format!("{} options are `{}`", named.len(), act.value),
                            candidates: named.iter().map(|&k| self.candidate(k)).collect(),
                        });
                    }
                }
            }
            v @ ("expand" | "collapse") => {
                let has = |s: &str| n.states.iter().any(|x| x == s);
                if reaches.contains(&v) {
                    vec![agent(v, "")]
                } else if has("expanded") || has("collapsed") {
                    let open = has("expanded");
                    if open == (v == "expand") {
                        Vec::new()
                    } else {
                        vec![a11y(A11yAct::Activate, &n.r#ref)]
                    }
                } else {
                    return refuse("neither expands nor collapses");
                }
            }
            "scroll" => {
                let page = |e: f32| (e * 0.8).max(40.0);
                let (dx, dy) = match act.value.as_str() {
                    "down" | "" => (0.0, page(n.rect[3])),
                    "up" => (0.0, -page(n.rect[3])),
                    "right" => (page(n.rect[2]), 0.0),
                    "left" => (-page(n.rect[2]), 0.0),
                    other => {
                        return Err(Refusal::new(format!(
                            "'{other}' is not up, down, left or right"
                        )));
                    }
                };
                vec![InjectedInput::Wheel {
                    x: n.rect[0] + n.rect[2] / 2.0,
                    y: n.rect[1] + n.rect[3] / 2.0,
                    delta_x: dx,
                    delta_y: dy,
                }]
            }
            "drag" => {
                if !n.draggable {
                    return refuse("is not draggable");
                }
                if act.to.is_empty() {
                    return Err(Refusal::new("drag names where: `drag:<target>:<to>`"));
                }
                let t = self.resolve(&act.to)?;
                let to = &self.nodes[t];
                if !to.drop_target {
                    return Err(Refusal::new(format!(
                        "`{}/{}` is not a drop target",
                        to.role, to.name
                    )));
                }
                // Picked up as confirm picks it up, put down on the target.
                vec![
                    a11y(A11yAct::Activate, &n.r#ref),
                    a11y(A11yAct::Activate, &to.r#ref),
                ]
            }
            "act" => {
                if act.name.is_empty() {
                    return Err(Refusal::new(
                        "act names the agent action: `act:<target>:<action>[:<value>]`",
                    ));
                }
                if !reaches.contains(&act.name.as_str()) {
                    return Err(Refusal::new(format!(
                        "`{}/{}` publishes no agent action `{}` (it has: {})",
                        n.role,
                        n.name,
                        act.name,
                        if reaches.is_empty() {
                            "none".to_owned()
                        } else {
                            reaches.join(", ")
                        }
                    )));
                }
                vec![agent(&act.name, &act.value)]
            }
            _ => unreachable!("checked against VERBS"),
        };
        Ok((i, events))
    }
}

impl super::state::Host {
    /// [`Semantic::to_act_on`] now; empty without a UI.
    pub(super) fn to_act_on(&self, world: &World) -> String {
        self.ui.as_ref().map_or(String::new(), |ui| {
            Semantic::new(ui.semantic(world)).to_act_on()
        })
    }
}

impl Probe {
    /// The semantic tree now; `None` without a UI.
    fn semantic(&self, world: &World) -> Option<Semantic> {
        Some(Semantic::new(self.host.ui.as_ref()?.semantic(world)))
    }

    /// `ui`: the UI's accessibility tree as a reader walks it, a parent
    /// before its children, each node with its ref, role, name, value,
    /// states and the actions `ui_act` takes on it; `within` keeps a
    /// selector's subtree. A refusal without a UI, or when `within`
    /// names no node.
    pub fn ui(&self, world: &World, within: Option<&str>) -> Value {
        let Some(tree) = self.semantic(world) else {
            return Refusal::new("the host has no UI").to_json();
        };
        let root = match within {
            Some(s) if !s.trim().is_empty() => match tree.resolve(s) {
                Ok(i) => Some(i),
                Err(r) => return r.to_json(),
            },
            _ => None,
        };
        let nodes: Vec<Value> = (0..tree.nodes.len())
            .filter(|&i| root.is_none_or(|r| tree.within(i, r)))
            .map(|i| tree.node_json(i))
            .collect();
        let focus = tree
            .nodes
            .iter()
            .find(|n| n.states.iter().any(|s| s == "focused"))
            .map_or("", |n| n.r#ref.as_str());
        json!({"ok": true, "tick": world.time().tick, "focus": focus, "nodes": nodes})
    }

    /// `ui_act`: one action on the node a selector names, as injected
    /// input that applies at the start of the next frame. Answers `{ ok,
    /// node }` with the node as it was, or `{ ok: false, error, candidates
    /// }`.
    pub fn ui_act(&mut self, world: &mut World, act: &UiAct) -> Value {
        let Some(tree) = self.semantic(world) else {
            return Refusal::new("the host has no UI").to_json();
        };
        match tree.plan(act) {
            Err(r) => r.to_json(),
            Ok((i, events)) => {
                for e in &events {
                    if !self.input_at(world, e, 0.0) {
                        return Refusal::new(format!("the input layer refused {}", e.to_json()))
                            .to_json();
                    }
                }
                json!({"ok": true, "node": tree.node_json(i), "events": events.len()})
            }
        }
    }

    /// The command channel's `ui:<action>:<selector>[:<arg>...]`.
    pub(super) fn ui_step(&mut self, world: &mut World, step: &CommandStep) -> Result<(), String> {
        let usage = "ui:<action>:<selector>[:<value>] (drag: ui:drag:<selector>:<to>; act: ui:act:<selector>:<action>[:<value>])";
        // `ui::<selector>` leaves the action out: `focus`, as a request's.
        let action = match step.args.first().map(String::as_str) {
            None | Some("") => UiAct::DEFAULT_ACTION.to_owned(),
            Some(a) => a.to_owned(),
        };
        let target = step.arg(1, usage)?.to_owned();
        let rest = step.args.get(2..).unwrap_or_default();
        let mut act = UiAct {
            target,
            action,
            ..UiAct::default()
        };
        match act.action.as_str() {
            "drag" => act.to = rest.join(":"),
            "act" => {
                act.name = rest.first().cloned().unwrap_or_default();
                act.value = rest.get(1..).unwrap_or_default().join(":");
            }
            _ => act.value = rest.join(":"),
        }
        let answer = self.ui_act(world, &act);
        if answer["ok"] == json!(true) {
            Ok(())
        } else {
            let mut why = answer["error"].as_str().unwrap_or("refused").to_owned();
            if let Some(c) = answer["candidates"].as_array() {
                let list: Vec<String> = c
                    .iter()
                    .map(|c| {
                        format!(
                            "@{} {}/{}",
                            c["ref"].as_str().unwrap_or(""),
                            c["role"].as_str().unwrap_or(""),
                            c["name"].as_str().unwrap_or("")
                        )
                    })
                    .collect();
                why.push_str(&format!(": {}", list.join(", ")));
            }
            Err(why)
        }
    }
}
