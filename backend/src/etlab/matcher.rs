use std::collections::{HashMap, HashSet};

use crate::models::{SlotKind, SubjectAttendance, TimetableDay};

fn normalize_title(s: &str) -> String {
    s.to_lowercase()
        .replace("(practical)", "")
        .replace("(theory)", "")
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Dynamically matches timetable slots (including labs without codes and generic "Elective" slots)
/// to the student's actual enrolled subjects from `Attendance By Subject with dutyleave`,
/// and returns subjects ordered cleanly by timetable appearance + remaining subjects.
pub fn resolve_timetable_and_sort_subjects(
    subjects: &mut Vec<SubjectAttendance>,
    timetable: &mut [TimetableDay],
) {
    let by_code: HashMap<String, usize> = subjects
        .iter()
        .enumerate()
        .map(|(i, s)| (s.code.clone(), i))
        .collect();

    let norm_names: Vec<(usize, String)> = subjects
        .iter()
        .enumerate()
        .map(|(i, s)| (i, normalize_title(&s.name)))
        .collect();

    let mut matched_indices: HashSet<usize> = HashSet::new();

    // Pass 1: Match explicit codes and lab/subject names
    for day in timetable.iter_mut() {
        for slot in day.slots.iter_mut() {
            if slot.kind == SlotKind::Free || slot.kind == SlotKind::Elective {
                continue;
            }

            if let Some(code) = &slot.subject_code {
                if let Some(&idx) = by_code.get(code) {
                    matched_indices.insert(idx);
                    slot.subject_name = Some(subjects[idx].name.clone());
                    continue;
                }
            }

            if let Some(slot_name) = &slot.subject_name {
                let norm_slot = normalize_title(slot_name);
                if norm_slot.is_empty() {
                    continue;
                }

                // Exact normalized name match, then substring match
                let found = norm_names
                    .iter()
                    .find(|(_, n)| *n == norm_slot)
                    .or_else(|| {
                        norm_names
                            .iter()
                            .find(|(_, n)| n.contains(&norm_slot) || norm_slot.contains(n.as_str()))
                    });

                if let Some(&(idx, _)) = found {
                    matched_indices.insert(idx);
                    slot.subject_code = Some(subjects[idx].code.clone());
                    slot.subject_name = Some(subjects[idx].name.clone());
                }
            }
        }
    }

    // Pass 2: Auto-resolve Elective slots using enrolled subjects not yet matched in timetable
    let unmatched_theory_or_any: Vec<usize> = subjects
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            !matched_indices.contains(i)
                && !s.subject_type.to_lowercase().contains("practical")
                && !s.subject_type.to_lowercase().contains("no university exam")
        })
        .map(|(i, _)| i)
        .chain(
            subjects
                .iter()
                .enumerate()
                .filter(|(i, _)| !matched_indices.contains(i))
                .map(|(i, _)| i),
        )
        .collect();

    if let Some(&elective_idx) = unmatched_theory_or_any.first() {
        let elective_code = subjects[elective_idx].code.clone();
        let elective_name = subjects[elective_idx].name.clone();

        for day in timetable.iter_mut() {
            for slot in day.slots.iter_mut() {
                if slot.kind == SlotKind::Elective
                    || (slot.kind != SlotKind::Free && slot.subject_code.is_none())
                {
                    if slot.kind == SlotKind::Elective {
                        matched_indices.insert(elective_idx);
                        slot.subject_code = Some(elective_code.clone());
                        slot.subject_name = Some(elective_name.clone());
                    }
                }
            }
        }
    }

    // Sort subjects by first appearance in the Mon-Fri timetable, keeping any remaining subjects after
    let mut appearance_order: HashMap<String, usize> = HashMap::new();
    let mut counter = 0usize;
    for day in timetable.iter() {
        for slot in day.slots.iter() {
            if let Some(code) = &slot.subject_code {
                appearance_order.entry(code.clone()).or_insert_with(|| {
                    let v = counter;
                    counter += 1;
                    v
                });
            }
        }
    }

    subjects.sort_by_key(|s| {
        appearance_order
            .get(&s.code)
            .copied()
            .unwrap_or(usize::MAX)
    });
}
