use crate::models::{
    ControlId, ControllerInfo, KeyBinding, LiveControllerState, MacroStep, MappingProfile,
    StepAction,
};
use crate::platform::KeyOutputBackend;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct RawGamepadSnapshot {
    pub controller: ControllerInfo,
    pub digital_buttons: HashSet<ControlId>,
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    pub left_trigger: f32,
    pub right_trigger: f32,
}

pub struct MappingEngine {
    active: bool,
    deadzone: f32,
    trigger_threshold: f32,
    bindings: HashMap<ControlId, KeyBinding>,
    back_triggers: HashMap<ControlId, Vec<ControlId>>,
    learning_trigger: bool,
    prev_controls: HashSet<ControlId>,
    held_bindings: HashMap<ControlId, KeyBinding>,
    last_snapshot: RawGamepadSnapshot,
}

impl MappingEngine {
    pub fn new(
        profile: &MappingProfile,
        back_triggers: &HashMap<ControlId, Vec<ControlId>>,
    ) -> Self {
        Self {
            active: false,
            deadzone: profile.deadzone,
            trigger_threshold: profile.trigger_threshold,
            bindings: profile.bindings.clone(),
            back_triggers: back_triggers.clone(),
            learning_trigger: false,
            prev_controls: HashSet::new(),
            held_bindings: HashMap::new(),
            last_snapshot: RawGamepadSnapshot::default(),
        }
    }

    pub fn set_learning_trigger(&mut self, learning: bool) {
        self.learning_trigger = learning;
    }

    pub fn set_back_triggers(
        &mut self,
        back_triggers: &HashMap<ControlId, Vec<ControlId>>,
        output: &mut dyn KeyOutputBackend,
    ) {
        self.release_all(output);
        self.back_triggers = back_triggers.clone();
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_active(&mut self, active: bool, output: &mut dyn KeyOutputBackend) {
        if self.active == active {
            return;
        }
        self.active = active;
        if !active {
            self.release_all(output);
        }
    }

    pub fn apply_profile(&mut self, profile: &MappingProfile, output: &mut dyn KeyOutputBackend) {
        self.release_all(output);
        self.deadzone = profile.deadzone;
        self.trigger_threshold = profile.trigger_threshold;
        self.bindings = profile.bindings.clone();
    }

    pub fn release_all(&mut self, output: &mut dyn KeyOutputBackend) {
        let held: Vec<KeyBinding> = self.held_bindings.drain().map(|(_, b)| b).collect();
        for binding in held {
            output.key_up(&binding);
        }
        output.release_all_modifiers();
    }

    pub fn handle_snapshot(
        &mut self,
        snapshot: RawGamepadSnapshot,
        output: &mut dyn KeyOutputBackend,
        macro_gen: &AtomicU64,
    ) -> (LiveControllerState, Vec<Vec<MacroStep>>) {
        if !snapshot.controller.connected {
            macro_gen.fetch_add(1, Ordering::SeqCst);
            self.release_all(output);
            self.prev_controls.clear();
            self.last_snapshot = snapshot.clone();
            return (
                LiveControllerState {
                    controller: snapshot.controller,
                    pressed: Vec::new(),
                    left_stick: [0.0, 0.0],
                    right_stick: [0.0, 0.0],
                    left_trigger: 0.0,
                    right_trigger: 0.0,
                    mapping_active: self.active,
                    last_triggered: None,
                    newly_pressed: Vec::new(),
                },
                Vec::new(),
            );
        }

        let current_controls = self.evaluate_controls(&snapshot);
        let mut newly_pressed: Vec<ControlId> = Vec::new();
        let mut newly_released: Vec<ControlId> = Vec::new();

        for ctrl in &self.prev_controls {
            if !current_controls.contains(ctrl) {
                newly_released.push(*ctrl);
            }
        }
        for ctrl in &current_controls {
            if !self.prev_controls.contains(ctrl) {
                newly_pressed.push(*ctrl);
            }
        }

        let mut macros_to_run: Vec<Vec<MacroStep>> = Vec::new();

        if self.active {
            for ctrl in &newly_released {
                if let Some(binding) = self.held_bindings.remove(ctrl) {
                    output.key_up(&binding);
                }
            }
            for ctrl in &newly_pressed {
                if let Some(binding) = self.bindings.get(ctrl).cloned() {
                    if binding.key == "__NONE__" {
                        // 显式映射为空（禁用）：不发送任何键盘事件
                        continue;
                    }
                    if binding.key == "__MACRO__" && !binding.sequence.is_empty() {
                        macros_to_run.push(binding.sequence);
                        continue;
                    }
                    output.key_down(&binding);
                    self.held_bindings.insert(*ctrl, binding);
                }
            }
        } else if !self.held_bindings.is_empty() {
            macro_gen.fetch_add(1, Ordering::SeqCst);
            self.release_all(output);
        }

        let last_triggered = if newly_pressed.contains(&ControlId::BackLeft) {
            Some(ControlId::BackLeft)
        } else if newly_pressed.contains(&ControlId::BackRight) {
            Some(ControlId::BackRight)
        } else {
            newly_pressed.first().copied()
        };
        self.prev_controls = current_controls.clone();
        self.last_snapshot = snapshot.clone();

        (
            LiveControllerState {
                controller: snapshot.controller,
                pressed: current_controls.into_iter().collect(),
                left_stick: snapshot.left_stick,
                right_stick: snapshot.right_stick,
                left_trigger: snapshot.left_trigger,
                right_trigger: snapshot.right_trigger,
                mapping_active: self.active,
                last_triggered,
                newly_pressed,
            },
            macros_to_run,
        )
    }

    pub fn current_live_state(&self) -> LiveControllerState {
        LiveControllerState {
            controller: self.last_snapshot.controller.clone(),
            pressed: self.prev_controls.iter().copied().collect(),
            left_stick: self.last_snapshot.left_stick,
            right_stick: self.last_snapshot.right_stick,
            left_trigger: self.last_snapshot.left_trigger,
            right_trigger: self.last_snapshot.right_trigger,
            mapping_active: self.active,
            last_triggered: None,
            newly_pressed: Vec::new(),
        }
    }

    fn evaluate_controls(&self, snapshot: &RawGamepadSnapshot) -> HashSet<ControlId> {
        let mut set = snapshot.digital_buttons.clone();

        if snapshot.left_trigger >= self.trigger_threshold {
            set.insert(ControlId::Lt);
        }
        if snapshot.right_trigger >= self.trigger_threshold {
            set.insert(ControlId::Rt);
        }

        let dz = self.deadzone;
        let [lx, ly] = snapshot.left_stick;
        if lx <= -dz {
            set.insert(ControlId::LsLeft);
        } else if lx >= dz {
            set.insert(ControlId::LsRight);
        }
        if ly <= -dz {
            set.insert(ControlId::LsUp);
        } else if ly >= dz {
            set.insert(ControlId::LsDown);
        }

        let [rx, ry] = snapshot.right_stick;
        if rx <= -dz {
            set.insert(ControlId::RsLeft);
        } else if rx >= dz {
            set.insert(ControlId::RsRight);
        }
        if ry <= -dz {
            set.insert(ControlId::RsUp);
        } else if ry >= dz {
            set.insert(ControlId::RsDown);
        }

        // 背键暗号匹配（录制新暗号期间临时跳过，避免被旧暗号吃掉原始按键）
        if !self.learning_trigger && !self.back_triggers.is_empty() {
            let mut matched_backs: Vec<ControlId> = Vec::new();
            let mut consumed: Vec<ControlId> = Vec::new();
            // 优先匹配按键数更多的组合暗号
            let mut entries: Vec<(&ControlId, &Vec<ControlId>)> =
                self.back_triggers.iter().collect();
            entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

            for (back_id, chord) in entries {
                if !chord.is_empty() && chord.iter().all(|c| set.contains(c)) {
                    matched_backs.push(*back_id);
                    consumed.extend(chord.iter().copied());
                }
            }
            for c in consumed {
                set.remove(&c);
            }
            for b in matched_backs {
                set.insert(b);
            }
        }

        set
    }
}

fn sleep_cancellable(ms: u32, macro_gen: &AtomicU64, expected_gen: u64) -> bool {
    let mut remaining = ms;
    while remaining > 0 {
        if macro_gen.load(Ordering::SeqCst) != expected_gen {
            return false;
        }
        let chunk = remaining.min(5);
        thread::sleep(Duration::from_millis(chunk as u64));
        remaining -= chunk;
    }
    macro_gen.load(Ordering::SeqCst) == expected_gen
}

pub fn spawn_macro_sequence(
    steps: Vec<MacroStep>,
    output: Arc<Mutex<Box<dyn KeyOutputBackend>>>,
    macro_gen: Arc<AtomicU64>,
    expected_gen: u64,
) {
    thread::Builder::new()
        .name("ds-keymap-macro".to_string())
        .spawn(move || {
            let mut held_in_macro: Vec<KeyBinding> = Vec::new();

            for step in steps {
                if macro_gen.load(Ordering::SeqCst) != expected_gen {
                    break;
                }
                match step {
                    MacroStep::Delay { ms } => {
                        if !sleep_cancellable(ms, &macro_gen, expected_gen) {
                            break;
                        }
                    }
                    MacroStep::Key {
                        key,
                        modifiers,
                        label,
                        action,
                        hold_ms,
                    } => {
                        let kb = KeyBinding {
                            key,
                            modifiers,
                            label,
                            sequence: Vec::new(),
                        };
                        match action {
                            StepAction::Tap => {
                                if let Ok(mut out) = output.lock() {
                                    out.key_down(&kb);
                                }
                                held_in_macro.push(kb.clone());
                                let completed =
                                    sleep_cancellable(hold_ms.clamp(5, 5000), &macro_gen, expected_gen);
                                if let Ok(mut out) = output.lock() {
                                    out.key_up(&kb);
                                }
                                if let Some(pos) = held_in_macro.iter().position(|x| x == &kb) {
                                    held_in_macro.remove(pos);
                                }
                                if !completed {
                                    break;
                                }
                            }
                            StepAction::Down => {
                                if let Ok(mut out) = output.lock() {
                                    out.key_down(&kb);
                                }
                                held_in_macro.push(kb);
                            }
                            StepAction::Up => {
                                if let Ok(mut out) = output.lock() {
                                    out.key_up(&kb);
                                }
                                if let Some(pos) = held_in_macro.iter().position(|x| x == &kb) {
                                    held_in_macro.remove(pos);
                                }
                            }
                        }
                    }
                }
            }

            // 序列结束或被中断时，自动抬起任何尚未释放的按键，彻底杜绝卡键
            if !held_in_macro.is_empty() {
                if let Ok(mut out) = output.lock() {
                    for kb in held_in_macro.into_iter().rev() {
                        out.key_up(&kb);
                    }
                }
            }
        })
        .ok();
}
