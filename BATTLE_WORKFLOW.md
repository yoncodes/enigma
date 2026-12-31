# Battle Rule and Parity Workflow

Use this workflow for every missing opcode, mechanic, formula, ordering issue,
or capture drift in the `battle` crate. It keeps battle rules explicit,
exact-key registered, data-driven, and owned by the layer that creates each
semantic state change, instead of letting individual fixtures become hidden
runtime policy.

## Evidence and fixture authority

- Select parity authority from the captured `fight.version`, not a fixture
  folder name. Fresh captures from the current protocol represent the engine
  contract.
- Replay captures may preserve an older fight version even when recorded by a
  newer client. Use their exact opcodes, config identities, and state
  transitions as discovery evidence, but do not let an older replay wire layout
  define current projection.
- Legacy captures are useful to discover exact opcodes/effect types and verify
  compatibility, not to define current timing, packet shape, or parity. Keep
  existing compatibility gates intact without adding production behavior solely
  to close a legacy parity difference.
- Select at least one known-good sentinel battle that exercises the changed
  subsystem before editing.

## Non-negotiable rules

- Config identifies each exact rule as `(opcode, type name, arguments)`, but
  raw numbers alone never prove its meaning.
- The exact registry is the only execution gateway. Every condition, behavior,
  and buff-act opcode must be registered before parsing, setup discovery,
  runtime dispatch, BattleCheck, or diagnostics may treat it as supported.
- Unregistered exact keys remain unsupported. No type-only fallback, opcode
  suffix/range inference, family normalization, direct handler call, or
  setup/round/mechanic branch may bypass registry lookup.
- Every newly implemented opcode must be verified against the description of
  each reached skill that uses it. A blank-description rule remains unsupported
  unless it is an internal lifecycle or structural marker whose single contract
  is established by exact config ownership, repeated authoritative capture
  observations, and a contrasting control without the marker. This exception
  does not apply to player-facing damage, healing, targeting, conditions,
  resources, durations, stacking, buffs, or other gameplay math.
- Skill descriptions define intended gameplay; client Lua may confirm
  client-visible phases, markers, and presentation behavior, but does not
  replace the description gate. If two plausible meanings remain, stop and
  record the live capture needed to distinguish them.
- A capture proves that an event or result occurred and where it appeared. It
  does not by itself justify a battle, hero, skill, buff, or packet branch.
- Existing `SkillPhase`, setup stages, event subscriptions, managers, and
  `RuleOp` commands own execution. Do not add a delay, suppression, cache,
  look-ahead, or reorder pass when one of those owners already expresses the
  lifecycle.
- Packet code renders committed semantic results. It never repairs state,
  timing, target selection, UID allocation, or ordering.
- Battle outcome owns the terminal boundary. A configured win target
  supersedes temporary roster depletion so registered survival/phase changes
  can resolve. Once the real terminal condition is committed, finish the
  current action and winning-side settlement, but do not start losing-side
  subscribers or new immediate actions. Never implement this as packet
  filtering or a battle/skill exception.
- Never collapse exact rules. Different opcodes, type names, config sources, or
  slots remain distinct even when their names, arguments, or current outputs
  look related. Add only the exact key proven by data.
- Related results usually mean multiple systems are interacting. Trace each
  condition, behavior, buff act, mechanic, manager change, event, and
  projection independently before deciding that any implementation can be
  shared.
- Sharing a pure helper or handler is allowed only when every exact registry
  entry remains independently addressable, keeps its own metadata, and can
  diverge later without changing sibling rules.
- New code must use the current registry macro, handler trait, `RuleOp`,
  manager, event, and test style already used by the owning family. Do not
  introduce a second declaration format or parallel routing path for one
  opcode.
- Editing the owning family's existing macro is preferred when it makes all
  exact declarations cleaner and scales to future entries. The macro change
  must preserve every opcode/type identity and metadata field, migrate the
  affected family consistently, and remove rather than duplicate declaration
  machinery.

## Required work checkpoint

Start every implementation slice with a short checkpoint before editing:

```text
Scope:     one exact rule or first parity divergence
Evidence:  config row + every reached skill description + Lua/capture facts used
Owner:     existing registry, phase, manager/mechanic, and projector
Gates:     focused test + target battle + known-good sentinel
```

If new evidence changes the scope or owner, update the checkpoint before
editing more code. Do not silently turn an investigation into a new policy or
shared refactor.

## 1. Freeze a baseline

Before editing:

1. Name the battle and exact first mismatch being investigated.
2. Run its focused tests and preview.
3. Select at least one known-good sentinel battle that exercises the changed
   subsystem.
4. Record whether each baseline already passes. Do not attribute an existing
   failure to the new work.

Do not work on a later mismatch while an earlier state mismatch can explain it.

## 2. Build the evidence record

Record this before choosing an implementation:

```text
Exact key:       opcode + type name
Config owner:    skill effect / buff / battle rule / psychube / destiny stone
Arguments:       raw condition, behavior, buff-act, and target values
Descriptions:    every reached skill description that uses the exact key, or
                 the checked absence for an internal-marker exception
Trigger:         setup stage, event kind, and SkillPhase if applicable
State owner:     manager or named mechanic
Expected result: semantic state change or action
Wire evidence:   relevant live frame, if available
Unknowns:        facts not yet proven
```

If the exact row cannot be reached from the current battle's heroes, equipment,
and stage rules, stop scanning it during runtime. Use BattleCheck offline.

If a skill description contradicts the current parser or a live capture, record
the contradiction and stop. Do not select whichever interpretation makes the
packet closer.

## 3. Find the missing leaf

Trace one path end to end:

```text
config row
  -> mandatory exact condition / behavior / buff-act registry lookup
  -> setup stage or event subscription and SkillPhase
  -> target resolver
  -> RuleOp command
  -> manager or mechanic commit
  -> semantic event
  -> packet projection
```

Use the first missing or incorrect node as the task. Do not add a second path
around it.

Do not replace two proven paths with one combined mechanic. If one skill
applies a buff and another buff act reacts to that committed change, preserve
both systems and the event between them. Similar final packets do not prove
shared ownership.

| First incorrect node | Correct owner |
| --- | --- |
| Unknown exact key or arguments | condition, behavior, or buff-act registry |
| Wrong time or number of firings | existing setup/event/`SkillPhase` route |
| Wrong target | target resolver or generic event participant resolution |
| Wrong durable value | owning manager or mechanic rule |
| Wrong damage number | exact damage rule and damage trace |
| Correct state but wrong frame ownership | semantic frame owner |
| Correct frames but wrong protobuf fields | packet projector |
| Wrong buff UID, stack, refresh, or delete | buff transaction planner |

## 4. Propose the smallest semantic change

Before editing, answer:

- Which existing owner should change?
- Which exact config key selects the rule?
- Which existing phase or event fires it?
- Which manager owns the resulting state?
- Which current test will fail before the fix?

Then inspect the nearest existing definitions and handler in the same family.
The proposed code must follow their macro declaration, trait implementation,
operation return type, module placement, and test structure. A locally novel
format requires a family-wide macro change, not a one-off declaration. Make
that change in the same slice only when it reduces repeated definitions for the
whole family and keeps exact rules independently addressable.

Reject the proposal if it requires any of these without new game evidence:

- a hero, stage, skill, or buff ID branch outside config/registry boundaries;
- a new generic function whose only purpose is to delay, suppress, reserve,
  fix up, promote, or reorder a result without a semantic owner;
- collecting results only to rewrite their packet order later;
- deduplicating repeated events instead of identifying their real phase and
  cardinality;
- grouping exact opcode/type entries into a family rule that erases their
  individual metadata or firing path;
- accepting an opcode through a type-only, suffix, range, normalized-family, or
  default parser route;
- calling a rule handler directly from setup, round, runtime, mechanic, packet,
  or BattleCheck code without first resolving its exact registry definition;
- replacing several interacting rules with one direct result because the final
  packet currently looks equivalent;
- seeding live packet values into runtime state;
- reading generated/live JSON paths from gameplay code;
- treating an unsupported operation as success, silently skipping it, or
  routing around its missing handler;
- changing a generic rule because one capture becomes closer.

An exact opcode may have distinct metadata when the opcode itself proves the
difference. Keep that declaration in its existing registry format; do not add a
parallel policy table or one-off helper.

## 5. Implement one vertical slice

Change only the missing nodes needed for this flow:

```text
exact registration -> semantic operation -> state commit -> event -> projection
```

Prefer an existing command and manager. Add a new command only when the state
owner cannot represent the mutation. Add packet fields only when an existing
semantic result lacks a projection.

Do not fix a second parity mismatch in the same slice.

Before testing, inspect the changed files for parity-only code:

```text
ID branch outside registry/data boundary       -> reject
unregistered opcode accepted by any path       -> reject
direct handler call bypassing registry lookup  -> reject
captured value or packet index in gameplay     -> reject
state mutation inside packet projection        -> reject
post-hoc frame/effect reorder                  -> reject
silent unsupported fallback                    -> reject
new timing/batching helper beside SkillPhase   -> reject
new local declaration style beside its family  -> reject
collapsed opcode/type identity or metadata     -> reject
combined result replacing interacting systems  -> reject
second macro or registry beside existing owner -> reject
```

## 6. Prove semantics before parity

Add one focused test at the lowest useful boundary. It should prove the exact
key, phase/cardinality, target, and committed state — not merely a copied JSON
shape.

Then run:

```powershell
$env:RUST_MIN_STACK = '8388608'
cargo fmt --all -- --check
cargo test -q -p battle <focused-test>
cargo test -q -p battle --lib
```

If shared runtime, manager, packet, or gameserver code changed, also run:

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --quiet
```

## 7. Compare parity in causal order

Compare in this order:

1. manager-owned state;
2. semantic events and their `SkillPhase`;
3. frame owner and nesting;
4. protobuf projection;
5. exact JSON parity.

Investigate the first divergence only. A later match does not validate an
earlier incorrect state transition.

Repeated live effects are presumed meaningful. For example, a mass attack may
publish one `TargetAttacked` event per target even though all events are
released at the shared `AfterHit` boundary. Never collapse them merely because
one passive appears once in another capture.

## 8. Run regression gates

After the focused test passes:

1. Run the source battle preview (when a capture is available).
2. Run every known battle that uses the changed exact key or subsystem.
3. Run the known-good sentinel selected in step 1.
4. Run BattleCheck for the source team and stage.
5. Confirm warnings are limited to rules reachable by that battle.

A parity improvement that regresses the sentinel is not a completed fix.

## 9. Stop and revert the slice when

- two attempts fail to move or narrow the first divergence;
- the fix needs a post-hoc delay, suppression, UID reservation, or packet edit;
- semantic state becomes less correct while JSON becomes closer;
- an unrelated battle regresses through the shared path;
- evidence supports multiple meanings and no current fixture distinguishes them.

Revert only the unproven slice, document the remaining unknown, and return to
the last passing baseline. Do not rename or polish the workaround into a rule.

## Completion checklist

- [ ] Exact key and raw arguments are preserved.
- [ ] Every executed opcode resolves through its exact registry entry; runtime,
      setup, BattleCheck, and diagnostics agree on support.
- [ ] No type fallback, numeric inference, default parser, or direct handler
      call bypasses the registry.
- [ ] No opcode, type, slot, source, event, or damage rule was collapsed into a
      related-looking rule.
- [ ] Shared helpers preserve separate registry entries, metadata, firing
      paths, and tests.
- [ ] Every reached skill using the new opcode was read, and its description
      agrees with the implemented semantics, or the narrow internal-marker
      exception is documented with repeated observations and a contrasting
      control.
- [ ] Raw config numbers were used for identity and arguments, not as the sole
      proof of meaning.
- [ ] The implementation matches the owning family's existing macro, trait,
      module, operation, and test style, or cleanly migrates that family's
      existing macro without adding a parallel format.
- [ ] Existing phase/event ownership drives timing and cardinality.
- [ ] One manager or mechanic owns durable state.
- [ ] No hero/stage/packet identity controls runtime logic.
- [ ] No delayed, suppressed, cached, or post-processed result hides a missing
      phase.
- [ ] Unsupported behavior is warned and skipped only through the documented
      runtime compatibility gate; malformed or missing definitions remain fatal.
- [ ] Transaction-only reactions declare their event and handler on the exact
      registry entry; the transaction drain contains no family dispatch calls.
- [ ] Focused semantic test passes.
- [ ] Source battle and known-good sentinel pass (when captures are available).
- [ ] Full battle tests pass; workspace checks run when shared code changed.
- [ ] Documentation records facts and open uncertainty without claiming parity
      that was not verified.
