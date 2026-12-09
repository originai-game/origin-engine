//! Conversations: started, said, viewed, advanced, chosen and stopped.

use super::*;
use crate::host::wire::ToJson;

pub fn og_story_start(world: u32, desc: Option<&[u8]>) -> Result<u32, String> {
    (|| {
        let d: crate::host::wire::StartDesc = crate::host::wire::decode(desc, "desc")?;
        if d.dialogue.is_empty() {
            return Err("StartDesc.dialogue names the dialogue to start".into());
        }
        let dialogue = d.dialogue;
        let node = Some(d.node.as_str()).filter(|s| !s.is_empty());
        let cast = cast_of(&d.cast.to_json(), "StartDesc")?;
        let var_values = d.vars.to_json();
        let mut vars = BTreeMap::new();
        if let Some(o) = var_values.as_object() {
            for (k, v) in o {
                let v = val_of(v).ok_or_else(|| {
                    format!("StartDesc.vars.{k} is a number, a boolean or a string")
                })?;
                vars.insert(k.clone(), v);
            }
        }
        let hold = d.hold;
        story(world, |lib, s| {
            s.start_held(lib, &dialogue, cast, vars, node, &hold)
        })?
    })()
}

/// The cast a desc names: speaker ids to entities.
fn cast_of(cast: &Value, desc: &str) -> Result<BTreeMap<String, u64>, String> {
    let mut out = BTreeMap::new();
    if let Some(o) = cast.as_object() {
        for (k, v) in o {
            let e = v
                .as_f64()
                .filter(|e| e.is_finite() && *e >= 0.0)
                .ok_or_else(|| format!("{desc}.cast.{k} is an entity"))?;
            out.insert(k.clone(), e as u64);
        }
    }
    Ok(out)
}

/// og.Story registered with the engine's world, for a call that needs the
/// story before any og.story.load: outside a system; inside one the story
/// must be there already.
pub(super) fn ensure_story(engine_id: u32, call: &str) -> Result<(), String> {
    let eng = engine(engine_id)?;
    match eng.world() {
        Ok(mut world) => {
            crate::engine::lazy::ensure(&eng, &mut world, STORY)?;
            grant(engine_id, Some(&mut world))
        }
        Err(_) if with(engine_id, |rt| rt.story.is_some()) => Ok(()),
        Err(e) => Err(format!(
            "the first {call} registers og.Story, which a system cannot do: call it (or og.story.load) once in setup ({e})"
        )),
    }
}

pub fn og_story_say(world: u32, conversation: u32, desc: Option<&[u8]>) -> Result<u32, String> {
    let d: crate::host::wire::SayDesc = crate::host::wire::decode(desc, "desc")?;
    let cast = cast_of(&d.cast.to_json(), "SayDesc")?;
    // Refused before og.Story is registered: a call that says nothing
    // leaves the world as it was.
    if d.text.is_empty() {
        return Err("SayDesc.text: a line said needs its text".into());
    }
    let known = |rt: &mut Rt| {
        let convs = rt.story.as_ref().map(|s| &s.convs);
        convs.is_some_and(|c| c.contains_key(&conversation))
    };
    if conversation != 0 && !with(world, known) {
        return Err(format!("no conversation {conversation}"));
    }
    // A line in a shot: og.story's system moves the camera, so it is
    // granted the virtual cameras' records as a loaded dialogue's shot
    // grants them.
    let shot = !d.shot.is_empty() && d.shot != "none";
    if shot {
        with(world, |rt| rt.say_shots = true);
    }
    ensure_story(world, "og.story.say")?;
    if shot && !with(world, |rt| rt.granted.contains(BRAIN)) {
        return Err(format!(
            "SayDesc.shot '{}': og.story is not yet granted {BRAIN}, which a system cannot do: say a line with a shot (or load a dialogue that has one) once in setup",
            d.shot
        ));
    }
    let eng = engine(world)?;
    let voice_ticks = if d.voice.is_empty() {
        0
    } else {
        load::voice(&eng, world, &d.voice)
            .map_err(|e| format!("SayDesc.voice '{}' does not load ({e})", d.voice))?
    };
    story(world, |_, s| {
        s.say_dynamic(
            conversation,
            og_story::Say {
                speaker: d.speaker,
                text: d.text,
                expression: d.expression,
                voice: d.voice,
                voice_ticks,
                shot: d.shot,
                cast,
            },
        )
    })?
}

pub fn og_story_respond(world: u32, speaker: f64, concept: String) -> Option<String> {
    let scope = if speaker.is_finite() && speaker > 0.0 {
        speaker as u64
    } else {
        0
    };
    let eng = engine(world).ok()?;
    crate::bind::play::match_rule_response(&eng, scope, &concept)
}

/// A speaker as a dialogue box shows it; one of a conversation without a
/// dialogue (og.story.say) is its id, as the game named it.
pub(super) fn speaker_view(
    engine: u32,
    d: Option<&Dialogue>,
    c: &og_story::Conv,
    id: &str,
    expression: &str,
) -> SpeakerView {
    let sp = d.and_then(|d| d.speaker(id));
    let name = match (d, sp) {
        (None, _) => id.to_string(),
        (_, sp) => sp.map_or(String::new(), |s| tr(engine, &s.name, &json!({}))),
    };
    let expression = if expression.is_empty() {
        sp.map_or("", |s| s.expression.as_str())
    } else {
        expression
    };
    SpeakerView {
        id: id.to_string(),
        name,
        entity: c.cast.get(id).copied().unwrap_or(0),
        portrait: sp.map_or("", |s| s.portrait.as_str()).to_string(),
        expression: expression.to_string(),
        side: sp.map_or("left", |s| s.side.as_str()).to_string(),
    }
}

pub(super) fn story_line(
    engine: u32,
    d: Option<&Dialogue>,
    c: &og_story::Conv,
    l: &og_story::Shown,
) -> StoryLine {
    let args = args_json(&l.args);
    let (text, spans) = line_text(engine, &l.key, &args, l.raw_text.as_deref());
    let chosen = l.chosen.as_ref().and_then(|(i, id)| {
        let choice = d?
            .nodes
            .iter()
            .flat_map(|n| &n.choices)
            .find(|c| &c.id == id)?;
        let (text, spans) = rich_line(engine, &choice.text.key, &args_json(&l.chosen_args));
        Some(ChosenView {
            index: *i,
            text,
            spans,
        })
    });
    StoryLine {
        seq: l.seq,
        node: d
            .and_then(|d| d.node(&l.node))
            .map_or(l.node.as_str(), |n| n.title.as_str())
            .to_string(),
        speaker: speaker_view(engine, d, c, &l.speaker, &l.expression),
        key: l.key.clone(),
        text,
        spans,
        args: args.into(),
        voice: l.voice.clone(),
        seen: l.seen,
        chosen,
    }
}

pub fn og_story_view(world: u32, conversation: u32) -> Option<crate::host::wire::DialogueView> {
    story_read(world, |lib, s| -> Option<DialogueView> {
        let c = s.convs.get(&conversation)?;
        // A conversation og.story.say started has no dialogue: no choices.
        let d = if c.is_dynamic() {
            None
        } else {
            Some(s.resolve_readonly(lib, conversation).ok()?)
        };
        let last = c.history.last();
        let mut choices = Vec::new();
        let mut timer = None;
        if c.wait == Wait::Choices
            && let Some(d) = &d
            && let Some(node) = d.node(&c.node)
        {
            for (i, ch) in node.choices.iter().enumerate() {
                let (visible, enabled, chance) = s.choice_state(lib, d, conversation, ch);
                if !visible {
                    continue;
                }
                let args = args_json(&s.choice_args(conversation, ch));
                let values = c.choice_values.get(&ch.id);
                let (reason_key, reason_args) = match &ch.reason {
                    Some(r) => (
                        r.key.clone(),
                        values.map_or_else(
                            || args_json(&s.args(lib, Some(d), conversation, &r.args)),
                            |v| args_json(&v.reason_args),
                        ),
                    ),
                    None => (String::new(), json!({})),
                };
                let check = ch.check.as_ref().map(|k| {
                    let target = values.and_then(|v| v.target).unwrap_or_else(|| {
                        match s.eval(lib, Some(d), conversation, &k.target) {
                            Some(Val::Num(n)) => n,
                            _ => 0.0,
                        }
                    });
                    CheckView {
                        stat: k.stat.clone(),
                        target: target as f32,
                        chance: chance as f32,
                        kind: if k.active { "active" } else { "passive" }.to_string(),
                    }
                });
                let (text, spans) = rich_line(world, &ch.text.key, &args);
                choices.push(ChoiceView {
                    index: i as u32,
                    id: ch.id.clone(),
                    text,
                    spans,
                    key: ch.text.key.clone(),
                    args: args.into(),
                    enabled,
                    reason: if enabled {
                        String::new()
                    } else {
                        tr(world, &reason_key, &reason_args)
                    },
                    reason_key,
                    reason_args: reason_args.into(),
                    visited: c.visited.contains(&format!("{}/{}", node.id, ch.id)),
                    kind: ch.kind.clone(),
                    check,
                    tags: json!(ch.tags).into(),
                });
            }
            if let (Some((left, total)), Some((_, t))) = (c.timer, &node.timer) {
                let default = node.choices.iter().position(|ch| &ch.id == t).unwrap_or(0);
                timer = Some(TimerView {
                    ticks_left: left,
                    ticks_total: total,
                    default_choice: default as u32,
                });
            }
        }
        let empty = og_story::Shown {
            node: c.node.clone(),
            step: 0,
            line_id: String::new(),
            speaker: og_story::NARRATOR.into(),
            key: String::new(),
            args: Vec::new(),
            voice: String::new(),
            expression: String::new(),
            shot: String::new(),
            seq: 0,
            seen: false,
            chosen: None,
            chosen_args: Vec::new(),
            voice_ticks: 0,
            voice_start: None,
            raw_text: None,
        };
        let l = last.unwrap_or(&empty);
        let args = args_json(&l.args);
        let (text, spans) = line_text(world, &l.key, &args, l.raw_text.as_deref());
        let d = d.as_deref();
        Some(DialogueView {
            conversation,
            node: d
                .and_then(|d| d.node(&c.node))
                .map_or(c.node.as_str(), |n| n.title.as_str())
                .to_string(),
            seq: l.seq,
            seen: l.seen,
            key: l.key.clone(),
            args: args.into(),
            text,
            spans,
            voice: l.voice.clone(),
            voice_ticks: if l.voice.is_empty() { 0 } else { l.voice_ticks },
            voice_ticks_left: if c.wait == Wait::Ended {
                0
            } else {
                l.voice_left(s.tick)
            },
            speaker: speaker_view(world, d, c, &l.speaker, &l.expression),
            shot: l.shot.clone(),
            choices,
            timer,
            last_check: c.last_roll.as_ref().map(|r| RollView {
                stat: r.stat.clone(),
                target: r.target as f32,
                roll: r.roll,
                passed: r.passed,
            }),
            held: c.wait == Wait::Held,
            ended: c.wait == Wait::Ended,
        })
    })
    .ok()
    .flatten()
}

pub fn og_story_graph(
    world: u32,
    dialogue: String,
) -> Result<Vec<crate::host::wire::GraphNode>, String> {
    use crate::host::wire::{GraphChoice, GraphNode};
    story(world, |lib, _| {
        let d = lib.dialogues.get(&dialogue).ok_or_else(|| {
            format!("no dialogue '{dialogue}' is loaded (og.story.load it first)")
        })?;
        Ok(d.graph()
            .into_iter()
            .map(|n| GraphNode {
                title: n.title,
                headers: json!(n.headers).into(),
                choices: n
                    .choices
                    .into_iter()
                    .map(|c| GraphChoice {
                        index: c.index,
                        id: c.id,
                        key: c.key,
                        tags: json!(c.tags).into(),
                        to: c.to,
                    })
                    .collect(),
                to: n.to,
            })
            .collect())
    })?
}

pub fn og_story_history(world: u32, conversation: u32) -> Vec<crate::host::wire::StoryLine> {
    story(world, |lib, s| -> Option<Vec<StoryLine>> {
        let c = s.convs.get(&conversation)?;
        let d = match lib.dialogues.get(&c.dialogue) {
            Some(d) => Some(&**d),
            None if c.is_dynamic() => None,
            None => return None,
        };
        Some(
            c.history
                .iter()
                .map(|l| story_line(world, d, c, l))
                .collect(),
        )
    })
    .ok()
    .flatten()
    .unwrap_or_default()
}

pub fn og_story_conversations(world: u32) -> Vec<u32> {
    story(world, |_, s| s.convs.keys().copied().collect()).unwrap_or_default()
}

pub fn og_story_advance(world: u32, conversation: u32) -> Result<(), String> {
    story(world, |lib, s| s.advance(lib, conversation)).and_then(|r| r)
}

pub fn og_story_choose(world: u32, conversation: u32, index: u32) -> Result<(), String> {
    story(world, |lib, s| s.choose(lib, conversation, index)).and_then(|r| r)
}

pub fn og_story_stop(world: u32, conversation: u32) -> bool {
    story(world, |_, s| s.stop(conversation)).unwrap_or(false)
}
