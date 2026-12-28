//! Where a rescuer walked, for the ally behind them. A straight line sticks at the first rock or
//! bridge head; where a player could walk, the ally can too. Never saved: it starts empty.
use super::super::combat_rules::Follow;
use super::super::distance;
use std::collections::VecDeque;

#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::encounter) struct Trail {
    points: VecDeque<[f32; 3]>,
    late_since: Option<u64>,
}

impl Trail {
    /// The rescuer is `at` now, the ally at `from`. `false`: they jumped, or are a whole list
    /// ahead, so there is no way to walk after them. An empty list starts only where the ally
    /// can go straight to them (`open`): nobody knows a way round whatever is between.
    pub fn note(&mut self, at: [f32; 3], from: [f32; 3], open: impl FnOnce() -> bool, rules: &Follow) -> bool {
        let step = distance(at, self.points.back().copied().unwrap_or(from));
        if step > rules.jump_m || self.points.len() >= rules.points {
            return false;
        }
        if step >= rules.point_m && (!self.points.is_empty() || open()) {
            self.points.push_back(at);
        }
        true
    }

    /// The ally can go straight to this point, or stands there: what lies before it is not needed.
    pub fn restart(&mut self, at: [f32; 3]) {
        self.points.clear();
        self.points.push_back(at);
    }

    /// `metres` further along the trail; `None` at its end. The last point stays, or the next one
    /// would start a new list.
    pub fn walk(&mut self, from: [f32; 3], mut metres: f32) -> Option<[f32; 3]> {
        let mut at = from;
        while let Some(&point) = self.points.front() {
            let left = distance(at, point);
            if left > metres {
                at = std::array::from_fn(|i| at[i] + (point[i] - at[i]) * metres / left);
                break;
            }
            at = point;
            if self.points.len() == 1 {
                break;
            }
            metres -= left;
            self.points.pop_front();
        }
        (at != from).then_some(at)
    }

    /// Whether the ally has been `late` without a break for as long as the rules allow.
    pub fn overdue(&mut self, late: bool, now_ms: u64, rules: &Follow) -> bool {
        if !late {
            self.late_since = None;
            return false;
        }
        now_ms.saturating_sub(*self.late_since.get_or_insert(now_ms)) >= rules.late_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Follow = Follow { point_m: 2.0, points: 8, direct_m: 8.0, jump_m: 15.0, late_m: 30.0, late_ms: 4000 };

    #[test]
    fn it_leads_round_the_corner_and_never_grows_past_its_list() {
        let mut trail = Trail::default();
        for at in [[2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 0.0, 2.0]] {
            assert!(trail.note(at, [0.0; 3], || true, &RULES));
        }
        assert_eq!(trail.points.len(), 3, "a point every two metres");
        assert_eq!(trail.walk([0.0; 3], 5.0), Some([4.0, 0.0, 1.0]));
        assert_eq!(trail.walk([4.0, 0.0, 1.0], 5.0), Some([4.0, 0.0, 2.0]));
        assert_eq!(trail.walk([4.0, 0.0, 2.0], 5.0), None);
        assert!(!trail.note([4.0, 0.0, 18.0], [0.0; 3], || true, &RULES), "a jump is no walk");
        let far = (1..100).take_while(|&i| trail.note([4.0, 0.0, 2.0 + 2.0 * i as f32], [0.0; 3], || false, &RULES)).count();
        assert_eq!((far, trail.points.len()), (7, 8), "one was left where the ally stands");
        let mut trail = Trail::default();
        assert!(trail.note([4.0, 0.0, 0.0], [0.0; 3], || false, &RULES));
        assert_eq!(trail.walk([0.0; 3], 5.0), None, "a list that starts behind a wall");
    }

    #[test]
    fn only_an_unbroken_delay_counts() {
        let mut trail = Trail::default();
        for (now, late, due) in [(0, true, false), (3000, true, false), (3500, false, false), (4000, true, false), (8000, true, true)] {
            assert_eq!(trail.overdue(late, now, &RULES), due, "{now}");
        }
    }
}
