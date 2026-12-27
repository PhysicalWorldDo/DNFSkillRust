//! Resolve references in independent namespaces. Historical holes are keyed by
//! the referencing definition so a missing ID cannot mask a new broken edge.
use crate::{bindings::*, model::*, source::Namespace};
use anyhow::{Context, Result, bail, ensure};
use dnf_core::ProfessionKey;
use std::collections::{BTreeMap, BTreeSet, HashSet};

const SLOT_HEADER: &str = "profession\tslots";
const LAYER_HEADER: &str =
    "namespace\tmotion\tsource\tlayer_index\tlayer_name\tclip\tstart_frame\tframes";

/// Compare both ways: an outdated exception must not silently enable a
/// previously fixed problem to return. Never accept duplicate exceptions.
pub fn check_rows(
    file: &str,
    text: &str,
    header: Option<&str>,
    actual: &BTreeSet<String>,
) -> Result<()> {
    let mut lines = text.lines();
    if let Some(header) = header {
        ensure!(lines.next() == Some(header), "{file}: expected {header:?}");
    }
    let mut expected = BTreeSet::new();
    for line in lines {
        ensure!(expected.insert(line.to_owned()), "{file}: duplicate {line}");
    }
    ensure!(
        actual == &expected,
        "{file}: unexpected: {:?}, stale: {:?}",
        actual.difference(&expected).take(5).collect::<Vec<_>>(),
        expected.difference(actual).take(5).collect::<Vec<_>>()
    );
    Ok(())
}

fn path(id: &str) -> String {
    id.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}
#[derive(Default)]
pub struct Graph {
    ids: HashSet<(&'static str, String)>,
    refs: Vec<(String, &'static str, String)>,
    characters: BTreeMap<String, (Namespace, CharacterScript)>,
    layer_exceptions: BTreeSet<String>,
}

impl Graph {
    pub fn define(&mut self, kind: &'static str, id: String) -> Result<()> {
        ensure!(self.ids.insert((kind, id.clone())), "duplicate {kind} {id}");
        Ok(())
    }
    fn edge(&mut self, owner: &str, kind: &'static str, id: String) {
        self.refs.push((owner.to_string(), kind, id));
    }
    pub fn skill(&mut self, s: &SkillScript, shared: bool) {
        let owner = format!("skill:{}", s.key);
        for id in &s.clips {
            self.edge(&owner, "motion", path(id))
        }
        if !shared {
            for id in s.motions.values() {
                self.edge(&owner, "motion", path(id))
            }
            for id in s.attacks.values() {
                self.edge(&owner, "attack", path(id))
            }
        }
        for id in &s.objects {
            self.edge(&owner, "object", id.to_string())
        }
        for id in s.voices.iter().chain(&s.effects).chain(s.cues.values()) {
            self.edge(&owner, "sound", id.clone());
        }
    }
    pub fn block(&mut self, ns: Namespace, b: &crate::Block) -> Result<Option<u32>> {
        let raw = b.header[0].as_str().unwrap();
        let owner = format!("{}:{raw}", b.kind);
        match b.kind.as_str() {
            "motion" => {
                let m = MotionScript::from_block(b)?;
                ensure!(!m.frames.is_empty(), "empty motion {raw}");
                self.define("motion", path(&m.id))?;
                for (index, layer) in m.layers.iter().enumerate() {
                    // -1 deliberately disables a layer. Other negative values
                    // have already been rejected by the schema parser.
                    if layer.start_frame >= 0 && layer.start_frame as usize >= m.frames.len() {
                        let namespace = match ns {
                            Namespace::Scene => "scene",
                            Namespace::Legacy => "legacy",
                            Namespace::Extension => "extension",
                        };
                        self.layer_exceptions.insert(format!(
                            "{namespace}\t{:?}\t{:?}\t{index}\t{:?}\t{:?}\t{}\t{}",
                            m.id,
                            m.source.as_deref().unwrap_or_default(),
                            layer.name,
                            layer.clip,
                            layer.start_frame,
                            m.frames.len()
                        ));
                    }
                    self.edge(&owner, "motion", path(&layer.clip))
                }
                for evt in m.frames.iter().flat_map(|f| &f.events) {
                    if matches!(evt.tag.as_str(), "play sound" | "play sound option")
                        && let Some(crate::Value::String(id)) = evt.args.first()
                        && !id.is_empty()
                    {
                        self.edge(&owner, "sound", id.clone());
                    }
                }
                return Ok(Some(m.layers.len().try_into()?));
            }
            "character" => {
                let c = CharacterScript::from_block(b)?;
                self.define("character", path(&c.id))?;
                self.characters.insert(c.id.clone(), (ns, c));
            }
            "attack" => {
                let a = AttackScript::from_block(b)?;
                self.define("attack", path(&a.id))?;
                for p in a.properties {
                    if matches!(p.tag.as_str(), "hit wav" | "hit info")
                        && let Some(crate::Value::String(id)) = p.args.first()
                        && !id.is_empty()
                        && !id.starts_with('[')
                    {
                        self.edge(&owner, "sound", id.clone());
                    }
                }
            }
            "object" => {
                let o = ObjectScript::from_block(b)?;
                self.define("object", o.id.to_string())?;
                for id in o.motions {
                    self.edge(&owner, "motion", path(&id))
                }
                for id in o.attacks {
                    self.edge(&owner, "attack", path(&id))
                }
                for id in o.sounds {
                    self.edge(&owner, "sound", id)
                }
            }
            "sound" => {
                let s = SoundScript::from_block(b)?;
                self.define("sound", s.id)?;
                for id in s
                    .members
                    .into_iter()
                    .chain(s.choices.into_iter().filter_map(|x| x.0))
                {
                    self.edge(&owner, "sound", id)
                }
            }
            "room" => {
                let r = RoomScript::from_block(b)?;
                self.define("room", path(&r.id))?;
                for a in r.animations {
                    self.edge(&owner, "motion", path(&a.motion))
                }
            }
            _ => bail!("unsupported {owner}"),
        }
        Ok(None)
    }
    pub fn check_layers(&self, jobs: &Self, exceptions: &str) -> Result<()> {
        let rows = self
            .layer_exceptions
            .union(&jobs.layer_exceptions)
            .cloned()
            .collect();
        check_rows(
            "layer-exceptions.tsv",
            exceptions,
            Some(LAYER_HEADER),
            &rows,
        )
    }

    /// Use the catalog's branch set, independent of the namespace declared by
    /// a source file. A missing slot binding cannot opt into legacy behavior.
    pub fn check_actors(
        &self,
        extensions: impl IntoIterator<Item = ProfessionKey>,
        owners: &BTreeMap<ProfessionKey, ProfessionKey>,
        allowed: &str,
    ) -> Result<()> {
        let mut rows = BTreeSet::new();
        for actor in extensions {
            let id = format!("{}:{}", actor.job, actor.branch);
            let owner = owners
                .get(&actor)
                .with_context(|| format!("{id}: expected extension profession and slot binding"))?;
            rows.insert(format!("{id}\t{}:{}", owner.job, owner.branch));
            let key = format!("job{}.{}", actor.job, actor.branch);
            let training = format!("training.{key}");
            let (ns, c) = self
                .characters
                .get(&training)
                .with_context(|| format!("missing character {training}"))?;
            ensure!(
                *ns == Namespace::Extension && c.job == actor.job,
                "{training}: expected extension job {}, got {ns:?} job {}",
                actor.job,
                c.job
            );
            // Match the renderer's fallback when no trial outfit was imported.
            let trial = format!("trial7142.{key}");
            if let Some((ns, t)) = self.characters.get(&trial) {
                ensure!(
                    *ns == Namespace::Extension
                        && t.job == actor.job
                        && t.weapon == c.weapon
                        && t.body_pattern == c.body_pattern
                        && t.outfit.as_deref() == Some("trial7142")
                        && !t.layers.is_empty(),
                    "{trial}: costume incompatible with {training}"
                );
            }
        }
        ensure!(
            owners.len() == rows.len(),
            "unexpected extension profession"
        );
        check_rows("slot-owners.tsv", allowed, Some(SLOT_HEADER), &rows)
    }
    pub fn unresolved(self, scope: &str) -> BTreeSet<String> {
        let mut missing = BTreeSet::new();
        for (owner, kind, id) in self.refs {
            let target = (kind, id);
            if !self.ids.contains(&target) {
                missing.insert(format!("{scope}\t{owner}\t{kind}\t{:?}", target.1));
            }
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        parse_document,
        source::{self, Bindings},
    };

    const RANGER: ProfessionKey = ProfessionKey::new(2, 1);

    fn character(graph: &mut Graph, ns: Namespace, id: &str, job: u32) {
        let text = format!(
            r#"character "{id}" schema 1 {{
                job {job}
                weapon "job2.1"
                body-pattern "body.img"
            }}"#
        );
        graph
            .block(ns, &parse_document(&text).unwrap().blocks[0])
            .unwrap();
    }

    #[test]
    fn ranger_needs_its_own_training_character_and_catalog_namespace() {
        let slots = BTreeMap::from([(RANGER, RANGER)]);
        let allowed = "profession\tslots\n2:1\t2:1\n";
        let mut graph = Graph::default();
        assert!(graph.check_actors([RANGER], &slots, allowed).is_err());
        character(&mut graph, Namespace::Extension, "training.job2.1", 2);
        graph.check_actors([RANGER], &slots, allowed).unwrap();
        for (ns, job) in [(Namespace::Extension, 3), (Namespace::Legacy, 2)] {
            let mut wrong = Graph::default();
            character(&mut wrong, ns, "training.job2.1", job);
            assert!(wrong.check_actors([RANGER], &slots, allowed).is_err());
        }

        // Switching the source namespace and removing the slot map still
        // satisfies the legacy syntax. It must fail the catalog check.
        let mut bindings = Bindings::default();
        source::visit(
            r#"namespace legacy
profession "2:1" schema 1 { bind "2:1:3" "2:1:3" 1 }
skill "2:1:3" schema 1 { source "skill/gunner/a.skl" }
"#,
            |ns, b, _| bindings.add(ns, b),
        )
        .unwrap();
        let expanded = bindings.expand().unwrap();
        assert!(
            graph
                .check_actors([RANGER], &expanded.slot_owners, allowed)
                .is_err()
        );
    }

    #[test]
    fn chaos_can_share_knight_slots_but_not_paladin_slots() {
        let mut graph = Graph::default();
        let knight = ProfessionKey::new(12, 1);
        let chaos = ProfessionKey::new(12, 2);
        let paladin = ProfessionKey::new(12, 3);
        let actors = [knight, chaos, paladin];
        for actor in actors {
            let id = format!("training.job12.{}", actor.branch);
            character(&mut graph, Namespace::Extension, &id, 12);
        }
        let allowed = "profession\tslots\n12:1\t12:1\n12:2\t12:1\n12:3\t12:3\n";
        let mut slots = BTreeMap::from([(knight, knight), (chaos, knight), (paladin, paladin)]);
        graph.check_actors(actors, &slots, allowed).unwrap();
        slots.insert(chaos, paladin);
        assert!(graph.check_actors(actors, &slots, allowed).is_err());
    }

    #[test]
    fn layer_exceptions_are_bound_to_source_track_and_bounds() {
        let world = Graph::default();
        let check = |ns, start, text: &str| -> Result<()> {
            let mut jobs = Graph::default();
            let source = format!(
                r#"motion "a.ani" schema 1 {{
                source "origin.ani"
                frame 0 {{ time 10ms }}
                layer "fx" {{ start-frame {start}; clip "child.ani" }}
            }}"#
            );
            jobs.block(ns, &parse_document(&source)?.blocks[0])?;
            world.check_layers(&jobs, text)
        };
        let row = "extension\t\"a.ani\"\t\"origin.ani\"\t0\t\"fx\"\t\"child.ani\"\t1\t1";
        let list = format!("{LAYER_HEADER}\n{row}\n");
        let ns = Namespace::Extension;
        check(ns, -1, LAYER_HEADER).unwrap();
        check(ns, 0, LAYER_HEADER).unwrap();
        check(ns, 1, &list).unwrap();
        assert!(check(ns, -2, LAYER_HEADER).is_err());
        assert!(check(ns, 1, LAYER_HEADER).is_err());
        assert!(check(ns, 0, &list).is_err());
        assert!(check(ns, 2, &list).is_err());
        assert!(check(Namespace::Legacy, 1, &list).is_err());
        assert!(check(ns, 1, &format!("{list}{row}\n")).is_err());
        for field in ["a.ani", "origin.ani", "\t0\t", "fx", "child.ani", "\t1\n"] {
            assert!(
                check(ns, 1, &list.replace(field, "changed")).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn repeated_historical_rows_cannot_hide_a_new_missing_binding() {
        let mut jobs = Graph::default();
        let source = r#"skill "2:1:3" schema 1 { source "x.skl"; clip "lost.ani" }"#;
        let skill = SkillScript::from_block(&parse_document(source).unwrap().blocks[0]).unwrap();
        jobs.skill(&skill, false);
        let missing = jobs.unresolved("professions");
        let row = "professions\tskill:2:1:3\tmotion\t\"lost.ani\"";
        check_rows("unresolved.tsv", row, None, &missing).unwrap();
        assert!(check_rows("unresolved.tsv", &format!("{row}\n{row}"), None, &missing).is_err());
        assert!(check_rows("unresolved.tsv", "", None, &missing).is_err());
    }
}
