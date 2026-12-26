//! Choosing a symbol for every appearance group under the rules of Sokoban.
//!
//! The decision is a dynamic program over two counters: `goals - boxes` (plus
//! one for a player standing on a goal) and whether a box has been placed. A
//! complete assignment is valid when the first counter is zero and at least one
//! box exists, which is exactly "as many boxes as goals".

#[cfg(not(creusot))]
use super::cluster::Cluster;
#[cfg(not(creusot))]
use super::mean_distance;
use crate::Cell;
#[cfg(creusot)]
use crate::MAX_BOARD_AXIS;
#[allow(unused_imports)]
use creusot_std::logic::{Int, Seq};
#[allow(unused_imports)]
use creusot_std::prelude::{
    Ghost, View, ensures, ghost, invariant, logic, pearlite, proof_assert, requires, snapshot,
    variant,
};
#[cfg(creusot)]
use creusot_std::std::cmp::PartialEq;

/// Appearances closer than this to the floor are drawn on it, so they can only
/// be floor or goals; everything else can only be a box.
const FLOOR_LINK: f32 = 0.10;
/// Score a choice gains when it agrees with a remembered tile. Large enough to
/// outvote the visual guess, small enough that the level constraints still win.
pub(super) const HINT_BONUS: f32 = 4.0;
/// Hair-thin tie-breaker above `classify::ON_GOAL_PENALTY` (`1e-4`), so a
/// single split-off `*` stays `(*, @)` instead of flipping the player to `+`
/// (`($, +)`), without being large enough to erase faint goal clusters.
const COVERED_GOAL_TIE: f32 = 2e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, creusot_std::model::DeepModel)]
pub(super) enum ClassChoice {
    Empty,
    Goal,
    Box,
    BoxOnGoal,
}

impl ClassChoice {
    pub fn cell(self) -> Cell {
        match self {
            Self::Empty => Cell::Empty,
            Self::Goal => Cell::Goal,
            Self::Box => Cell::Box,
            Self::BoxOnGoal => Cell::BoxOnGoal,
        }
    }
}

/// One symbol an appearance group may take, with its effect on the counters.
#[derive(Debug, Clone, Copy)]
pub(super) struct Choice {
    pub class: ClassChoice,
    /// Contribution to `goals - boxes + player_on_goal`.
    pub diff: i64,
    /// Contribution to the box count.
    pub boxes: i64,
    pub score: f32,
}

impl Choice {
    const fn new(class: ClassChoice, diff: i64, boxes: i64, score: f32) -> Self {
        Self {
            class,
            diff,
            boxes,
            score,
        }
    }
}

/// The choices available to one appearance group.
#[derive(Debug, Clone)]
pub(super) struct ClusterOptions {
    pub cluster: usize,
    pub options: Vec<Choice>,
}

#[cfg(not(creusot))]
pub(super) fn build(
    clusters: &[Cluster],
    index: usize,
    anchor_border: [f32; 3],
    valid_total: usize,
    all_classes: bool,
    corner: bool,
    hint: Option<ClassChoice>,
) -> ClusterOptions {
    let cluster = &clusters[index];
    let distance = mean_distance(cluster.border, anchor_border);
    let background = (1.0 - distance / 0.12).clamp(0.0, 1.0);
    let marker = (cluster.marker / 0.30).clamp(0.0, 1.0);
    let edge = (cluster.edge / 0.20).clamp(0.0, 1.0);
    let peak = (cluster.peak * (1.0 - cluster.sparse)).clamp(0.0, 1.0);
    let size_score = 0.5 * (cluster.len() as f32 / valid_total.max(1) as f32).sqrt();

    // Tiny goal dots barely move the centre average (`marker`) but do peak
    // locally, so plain floor must also be penalised for a localized deviation.
    let plain = (1.0 - peak / 0.35).clamp(0.0, 1.0);
    let empty = 3.0 * background * background + 0.8 * (1.0 - marker) * plain + size_score;
    let goal = 3.0 * background * background + 2.5 * marker + 3.0 * peak + 0.3 * size_score;
    let box_score = 2.5 * (1.0 - background) * (1.0 - background) + 0.6 * edge + 0.2 * size_score;
    // A goal under a box is barely visible through the sprite, so the equal
    // box/goal count constraint decides; this only outvotes flipping `@` to `+`.
    let box_on_goal = box_score + COVERED_GOAL_TIE;

    let size = cluster.len() as i64;
    let empty_choice = Choice::new(ClassChoice::Empty, 0, 0, empty);
    let goal_choice = Choice::new(ClassChoice::Goal, size, 0, goal);
    let box_choice = Choice::new(ClassChoice::Box, -size, size, box_score);
    let box_on_goal_choice = Choice::new(ClassChoice::BoxOnGoal, 0, size, box_on_goal);

    // A remembered tile may contradict the floor link; the rules still decide
    // whether the assignment works out. A box wedged into a wall corner stays
    // impossible, learned or not.
    let wanted = |class: ClassChoice| {
        let on_floor = matches!(class, ClassChoice::Empty | ClassChoice::Goal);
        all_classes || Some(class) == hint || on_floor == (distance < FLOOR_LINK)
    };
    let mut options = Vec::new();
    for (choice, allowed) in [
        (empty_choice, wanted(ClassChoice::Empty)),
        (goal_choice, wanted(ClassChoice::Goal)),
        (box_choice, !corner && wanted(ClassChoice::Box)),
        (box_on_goal_choice, wanted(ClassChoice::BoxOnGoal)),
    ] {
        if allowed {
            options.push(choice);
        }
    }
    if let Some(hint) = hint {
        for option in &mut options {
            if option.class == hint {
                option.score += HINT_BONUS;
            }
        }
        // Try the remembered symbol first: a good solution found early makes
        // the score bound prune the rest of the search.
        if let Some(position) = options.iter().position(|option| option.class == hint) {
            let hinted = options.remove(position);
            options.insert(0, hinted);
        }
    }
    ClusterOptions {
        cluster: index,
        options,
    }
}

/// Best scoring valid assignment, or `None` when no assignment satisfies the
/// counters.
///
/// The search is a dynamic program over (difference, has a box) so a board with
/// many appearance groups stays polynomial. Without `require_valid` the groups
/// are independent and the best symbol per group is enough.
/// Maximum number of cells on a detected board, used as the bound on option
/// differences and group counts coming from inference.
#[logic(open, inline)]
pub fn max_board_cells() -> Int {
    pearlite! { MAX_BOARD_AXIS@ * MAX_BOARD_AXIS@ }
}

/// Whether each group has at most one option per class.
#[logic(open)]
pub fn unique_choice_classes(choices: Seq<Choice>) -> bool {
    pearlite! {
        forall<a, b>
            0 <= a && a < choices.len() && 0 <= b && b < choices.len()
            && a != b
            ==> choices[a].class != choices[b].class
    }
}

#[logic(open)]
pub fn unique_classes(options: Seq<ClusterOptions>) -> bool {
    pearlite! {
        forall<g> 0 <= g && g < options.len()
            ==> unique_choice_classes(options[g].options@)
    }
}

/// Contribution to the goal/box imbalance of the class's option, defaulting to
/// zero when the class is absent. Groups have at most four options.
#[logic(open)]
pub fn choice_diff(choices: Seq<Choice>, class: ClassChoice) -> Int {
    pearlite! {
        if choices.len() > 0 && choices[0].class == class {
            choices[0].diff@
        } else if choices.len() > 1 && choices[1].class == class {
            choices[1].diff@
        } else if choices.len() > 2 && choices[2].class == class {
            choices[2].diff@
        } else if choices.len() > 3 && choices[3].class == class {
            choices[3].diff@
        } else {
            0
        }
    }
}

/// Contribution to the box count of the class's option, defaulting to zero
/// when the class is absent. Groups have at most four options.
#[logic(open)]
pub fn choice_boxes(choices: Seq<Choice>, class: ClassChoice) -> Int {
    pearlite! {
        if choices.len() > 0 && choices[0].class == class {
            choices[0].boxes@
        } else if choices.len() > 1 && choices[1].class == class {
            choices[1].boxes@
        } else if choices.len() > 2 && choices[2].class == class {
            choices[2].boxes@
        } else if choices.len() > 3 && choices[3].class == class {
            choices[3].boxes@
        } else {
            0
        }
    }
}

/// Looking up the class of option `j` in a group returns that option's fields.
#[logic]
#[requires(unique_choice_classes(choices))]
#[requires(0 <= j && j < choices.len() && choices.len() <= 4)]
#[ensures(choice_diff(choices, choices[j].class) == choices[j].diff@)]
#[ensures(choice_boxes(choices, choices[j].class) == choices[j].boxes@)]
pub fn choice_lookup_is(choices: Seq<Choice>, j: Int) {
    if j == 0 {
        proof_assert!(choices[0].class == choices[j].class);
    } else if j == 1 {
        proof_assert!(choices[0].class != choices[j].class);
        proof_assert!(choices[1].class == choices[j].class);
    } else if j == 2 {
        proof_assert!(choices[0].class != choices[j].class);
        proof_assert!(choices[1].class != choices[j].class);
        proof_assert!(choices[2].class == choices[j].class);
    } else {
        proof_assert!(j == 3);
        proof_assert!(choices[0].class != choices[j].class);
        proof_assert!(choices[1].class != choices[j].class);
        proof_assert!(choices[2].class != choices[j].class);
        proof_assert!(choices[3].class == choices[j].class);
    }
}

/// Whether the chosen option of group `options[i]` has a box.
#[logic(open)]
pub fn group_has_box(options: Seq<ClusterOptions>, chosen: Seq<ClassChoice>, i: Int) -> bool {
    pearlite! {
        exists<j>
            0 <= j && j < options[i].options@.len()
            && options[i].options@[j].class == chosen[i]
            && options[i].options@[j].boxes@ > 0
    }
}

/// Whether some chosen group from `index` onward has a box.
#[logic(open)]
pub fn suffix_has_box(options: Seq<ClusterOptions>, chosen: Seq<ClassChoice>, index: Int) -> bool {
    pearlite! {
        exists<i> index <= i && i < options.len() && group_has_box(options, chosen, i)
    }
}

/// Prefix sums over the chosen options: `prefix[0] == 0` and each step adds
/// the chosen option's imbalance.
#[logic(open)]
pub fn prefix_sums(
    options: Seq<ClusterOptions>,
    chosen: Seq<ClassChoice>,
    prefix: Seq<Int>,
) -> bool {
    pearlite! {
        chosen.len() == options.len()
        && prefix.len() == options.len() + 1
        && prefix[0] == 0
        && (forall<i> 0 <= i && i < options.len()
            ==> prefix[i + 1] == prefix[i] + choice_diff(options[i].options@, chosen[i]))
    }
}

#[requires(options@.len() <= max_board_cells())]
#[requires(forall<g> 0 <= g && g < options@.len()
    ==> options@[g].options@.len() <= 4)]
#[requires(forall<g, o>
    0 <= g && g < options@.len()
    && 0 <= o && o < options@[g].options@.len()
    ==> options@[g].options@[o].diff@ >= -max_board_cells()
        && options@[g].options@[o].diff@ <= max_board_cells())]
#[requires(4 * max_board_cells() * max_board_cells() + 2 <= usize::MAX@)]
#[requires(unique_classes(options@))]
#[ensures(match result {
    Some((_, chosen)) => {
        chosen@.len() == options@.len()
        && (forall<i> 0 <= i && i < options@.len() ==> {
            exists<j>
                0 <= j && j < options@[i].options@.len()
                && options@[i].options@[j].class == chosen@[i]
                && option_allowed(options@[i].cluster, options@[i].options@[j], forced)
        })
    }
    None => true,
})]
fn solve_valid(
    options: &[ClusterOptions],
    player_on_goal: bool,
    forced: Option<(usize, ClassChoice)>,
) -> Option<(f32, Vec<ClassChoice>)> {
    // Every group can move the goal/box difference by at most its own size.
    let mut offset: i64 = 0;
    let mut group_index = 0usize;
    #[invariant(group_index@ <= options@.len())]
    #[invariant(offset@ >= 0)]
    #[invariant(offset@ <= group_index@ * max_board_cells())]
    while group_index < options.len() {
        let mut group_offset: i64 = 0;
        let mut option_index = 0usize;
        #[invariant(option_index@ <= options@[group_index@].options@.len())]
        #[invariant(group_offset@ >= 0)]
        #[invariant(group_offset@ <= max_board_cells())]
        while option_index < options[group_index].options.len() {
            let abs = options[group_index].options[option_index].diff.abs();
            if abs > group_offset {
                group_offset = abs;
            }
            option_index += 1;
        }
        offset += group_offset;
        group_index += 1;
    }
    proof_assert!(offset@ >= 0);
    proof_assert!(offset@ <= max_board_cells() * max_board_cells());
    let width_i = offset * 2 + 1;
    proof_assert!(width_i@ == offset@ * 2 + 1);
    let width = width_i as usize;
    proof_assert!(width@ == width_i@);
    let states = width * 2;
    proof_assert!(states@ == width@ * 2);
    proof_assert!(states@ == 4 * offset@ + 2);
    let unreachable = f32::NEG_INFINITY;

    // Layer 0: no groups decided, difference zero, no box yet.
    let mut scores = vec![unreachable; states];
    let initial_state = offset as usize * 2;
    proof_assert!(initial_state@ == offset@ * 2);
    proof_assert!(initial_state@ < states@);
    scores[initial_state] = 0.0;
    let mut layers: Vec<Vec<Option<Back>>> = Vec::with_capacity(options.len());

    group_index = 0;
    #[invariant(group_index@ <= options@.len())]
    #[invariant(layers@.len() == group_index@)]
    #[invariant(scores@.len() == states@)]
    #[invariant(forall<k> 0 <= k && k < layers@.len() ==> layers@[k]@.len() == states@)]
    #[invariant(states@ <= 4 * max_board_cells() * max_board_cells() + 2)]
    while group_index < options.len() {
        let group = &options[group_index];
        let mut next = vec![unreachable; states];
        let mut back: Vec<Option<Back>> = vec![None; states];
        let mut state = 0usize;
        #[invariant(state@ <= states@)]
        #[invariant(next@.len() == states@)]
        #[invariant(back@.len() == states@)]
        while state < states {
            let score = scores[state];
            if score == unreachable {
                state += 1;
                continue;
            }
            let difference = (state / 2) as i64 - offset;
            let had_box = state % 2 == 1;
            let mut option_index = 0usize;
            #[invariant(option_index@ <= group.options@.len())]
            #[invariant(next@.len() == states@)]
            #[invariant(back@.len() == states@)]
            while option_index < group.options.len() {
                let choice = &group.options[option_index];
                let blocked = match forced {
                    Some((cluster, class)) => cluster == group.cluster && class != choice.class,
                    None => false,
                };
                if !blocked {
                    let balance = difference + offset + choice.diff;
                    if balance >= 0 && balance <= offset * 2 {
                        proof_assert!(balance@ >= 0 && balance@ <= offset@ * 2);
                        let balance_index = balance as usize;
                        proof_assert!(balance_index@ == balance@);
                        let has_box = had_box || choice.boxes > 0;
                        let target = balance_index * 2 + if has_box { 1usize } else { 0usize };
                        proof_assert!(target@ < states@);
                        let score = score + choice.score;
                        if score > next[target] {
                            next[target] = score;
                            back[target] = Some(Back {
                                option: option_index as u8,
                                previous_had_box: had_box,
                            });
                        }
                    }
                }
                option_index += 1;
            }
            state += 1;
        }
        layers.push(back);
        scores = next;
        group_index += 1;
    }

    let final_difference = -i64::from(player_on_goal);
    if final_difference.abs() > offset {
        return None;
    }
    // Exactly balanced and at least one box on the board.
    let final_balance = final_difference + offset;
    proof_assert!(final_balance@ >= 0);
    proof_assert!(final_balance@ <= offset@);
    let mut state = (final_balance as usize) * 2 + 1;
    proof_assert!(state@ < states@);
    let score = scores[state];
    if score == unreachable {
        return None;
    }

    let mut chosen = vec![ClassChoice::Empty; options.len()];
    let mut index = options.len();
    #[invariant(index@ <= options@.len())]
    #[invariant(layers@.len() == options@.len())]
    #[invariant(chosen@.len() == options@.len())]
    #[invariant(state@ < states@)]
    #[invariant(forall<i> index@ <= i && i < options@.len() ==> {
        exists<j>
            0 <= j && j < options@[i].options@.len()
            && options@[i].options@[j].class == chosen@[i]
            && option_allowed(options@[i].cluster, options@[i].options@[j], forced)
    })]
    while index > 0 {
        index -= 1;
        proof_assert!(index@ < options@.len());
        proof_assert!(state@ < states@);
        let back = layers[index][state]?;
        let option_index = back.option as usize;
        if option_index >= options[index].options.len() {
            return None;
        }
        let choice = options[index].options[option_index];
        let allowed = match forced {
            Some((cluster, class)) => !(cluster == options[index].cluster && class != choice.class),
            None => true,
        };
        if !allowed {
            return None;
        }
        chosen[index] = choice.class;
        proof_assert!(options@[index@].options@[option_index@].class == chosen@[index@]);
        proof_assert!(option_allowed(
            options@[index@].cluster,
            options@[index@].options@[option_index@],
            forced,
        ));
        proof_assert!(forall<i> index@ <= i && i < options@.len() ==> {
            exists<j>
                0 <= j && j < options@[i].options@.len()
                && options@[i].options@[j].class == chosen@[i]
                && option_allowed(options@[i].cluster, options@[i].options@[j], forced)
        });
        let balance = (state / 2) as i64 - choice.diff;
        if balance < 0 || balance > offset * 2 {
            return None;
        }
        proof_assert!(balance@ >= 0 && balance@ <= offset@ * 2);
        let balance_index = balance as usize;
        proof_assert!(balance_index@ == balance@);
        state = balance_index * 2
            + if back.previous_had_box {
                1usize
            } else {
                0usize
            };
    }
    Some((score, chosen))
}

/// Whether a chosen group before `end` has a box.
#[logic(open)]
pub fn prefix_has_box(options: Seq<ClusterOptions>, chosen: Seq<ClassChoice>, end: Int) -> bool {
    pearlite! {
        exists<i> 0 <= i && i < end && group_has_box(options, chosen, i)
    }
}

/// Checks that the reconstructed assignment balances goals and boxes and
/// includes at least one box. The executable scan mirrors the logical prefix
/// and box conditions used by the solver contract.
#[requires(options@.len() <= max_board_cells())]
#[requires(forall<g> 0 <= g && g < options@.len()
    ==> options@[g].options@.len() <= 4)]
#[requires(forall<g, o>
    0 <= g && g < options@.len()
    && 0 <= o && o < options@[g].options@.len()
    ==> options@[g].options@[o].diff@ >= -max_board_cells()
        && options@[g].options@[o].diff@ <= max_board_cells())]
#[requires(unique_classes(options@))]
#[requires(chosen@.len() == options@.len())]
#[ensures(result ==> {
    exists<prefix: Seq<Int>>
        prefix_sums(options@, chosen@, prefix)
        && prefix[options@.len()] == if player_on_goal { -1 } else { 0 }
    && suffix_has_box(options@, chosen@, 0)
})]
fn solution_valid(
    options: &[ClusterOptions],
    chosen: &[ClassChoice],
    player_on_goal: bool,
) -> bool {
    let mut diff: i64 = 0;
    let mut has_box = false;
    let mut prefix: Ghost<Seq<i64>> = Seq::new();
    ghost! {
        prefix.push_back(0);
    };
    let mut i = 0usize;
    #[invariant(i@ <= options@.len())]
    #[invariant(prefix@.len() == i@ + 1)]
    #[invariant(prefix@[0] == 0)]
    #[invariant(prefix@[i@] == diff@)]
    #[invariant(diff@ >= -(i@ * max_board_cells())
        && diff@ <= i@ * max_board_cells())]
    #[invariant(forall<k> 0 <= k && k < i@
        ==> prefix@[k + 1] == prefix@[k]
            + choice_diff(options@[k].options@, chosen@[k]))]
    #[invariant(has_box == prefix_has_box(options@, chosen@, i@))]
    while i < options.len() {
        let mut found = false;
        let mut found_index = 0usize;
        let mut d = 0i64;
        let mut b = 0i64;
        let mut j = 0usize;
        #[invariant(j@ <= options@[i@].options@.len())]
        #[invariant(!found ==> forall<k> 0 <= k && k < j@
            ==> options@[i@].options@[k].class != chosen@[i@])]
        #[invariant(found ==> found_index@ < j@
            && found_index@ < options@[i@].options@.len()
            && options@[i@].options@[found_index@].class == chosen@[i@]
            && d@ == options@[i@].options@[found_index@].diff@
            && b@ == options@[i@].options@[found_index@].boxes@)]
        while j < options[i].options.len() {
            let option = options[i].options[j];
            if !found && option.class == chosen[i] {
                found = true;
                found_index = j;
                d = option.diff;
                b = option.boxes;
            }
            j += 1;
        }
        if !found {
            return false;
        }
        let _ = found_index;
        proof_assert!(unique_choice_classes(options@[i@].options@));
        let _ = snapshot! { choice_lookup_is(options@[i@].options@, found_index@) };
        proof_assert!(choice_diff(options@[i@].options@, chosen@[i@]) == d@);
        proof_assert!(choice_boxes(options@[i@].options@, chosen@[i@]) == b@);
        proof_assert!(group_has_box(options@, chosen@, i@) == (b@ > 0));
        proof_assert!(prefix_has_box(options@, chosen@, i@ + 1)
            == (prefix_has_box(options@, chosen@, i@) || group_has_box(options@, chosen@, i@)));
        proof_assert!(d@ >= -max_board_cells() && d@ <= max_board_cells());
        diff += d;
        if b > 0 {
            has_box = true;
        }
        ghost! {
            prefix.push_back(diff);
        };
        i += 1;
    }
    let valid = i == options.len() && diff == -i64::from(player_on_goal) && has_box;
    if valid {
        proof_assert!(prefix_sums(options@, chosen@, prefix@));
        proof_assert!(prefix@[options@.len()] == if player_on_goal { -1 } else { 0 });
        proof_assert!(suffix_has_box(options@, chosen@, 0));
    }
    valid
}

#[requires(options@.len() <= max_board_cells())]
#[requires(forall<g> 0 <= g && g < options@.len()
    ==> options@[g].options@.len() <= 4)]
#[requires(forall<g, o>
    0 <= g && g < options@.len()
    && 0 <= o && o < options@[g].options@.len()
    ==> options@[g].options@[o].diff@ >= -max_board_cells()
        && options@[g].options@[o].diff@ <= max_board_cells())]
#[requires(4 * max_board_cells() * max_board_cells() + 2 <= usize::MAX@)]
#[requires(unique_classes(options@))]
#[ensures(match result {
    Some((_, chosen)) => {
        chosen@.len() == options@.len()
        && (forall<i> 0 <= i && i < options@.len() ==> {
            exists<j>
                0 <= j && j < options@[i].options@.len()
                && options@[i].options@[j].class == chosen@[i]
                && option_allowed(options@[i].cluster, options@[i].options@[j], forced)
        })
    }
    None => true,
})]
#[ensures(if require_valid {
    match result {
        Some((_, chosen)) => {
            exists<prefix: Seq<Int>>
                prefix_sums(options@, chosen@, prefix)
                && prefix[options@.len()] == if player_on_goal { -1 } else { 0 }
            && suffix_has_box(options@, chosen@, 0)
        }
        None => true,
    }
} else {
    true
})]
pub(super) fn solve(
    options: &[ClusterOptions],
    player_on_goal: bool,
    require_valid: bool,
    forced: Option<(usize, ClassChoice)>,
) -> Option<(f32, Vec<ClassChoice>)> {
    if !require_valid {
        return visual_best(options, forced);
    }
    let candidate = solve_valid(options, player_on_goal, forced);
    match candidate {
        Some((score, chosen)) => {
            if !solution_valid(options, &chosen, player_on_goal) {
                return None;
            }
            Some((score, chosen))
        }
        None => None,
    }
}

/// Whether an option is permitted by the optional forced appearance/class.
#[logic(open)]
pub fn option_allowed(
    group_cluster: usize,
    choice: Choice,
    forced: Option<(usize, ClassChoice)>,
) -> bool {
    pearlite! {
        match forced {
            Some((cluster, class)) =>
                !(group_cluster == cluster && class != choice.class),
            None => true,
        }
    }
}

/// Best symbol per group when no rule has to hold.
#[ensures(match result {
    Some((_, chosen)) => {
        chosen@.len() == options@.len()
        && forall<i> 0 <= i && i < options@.len() ==> {
            exists<j>
                0 <= j && j < options@[i].options@.len()
                && options@[i].options@[j].class == chosen@[i]
                && option_allowed(options@[i].cluster, options@[i].options@[j], forced)
                && (forall<k>
                    0 <= k && k < options@[i].options@.len()
                    && option_allowed(options@[i].cluster, options@[i].options@[k], forced)
                    ==> !(options@[i].options@[k].score > options@[i].options@[j].score))
        }
    }
    None => exists<i>
        0 <= i && i < options@.len()
        && (forall<j>
            0 <= j && j < options@[i].options@.len()
            ==> !option_allowed(options@[i].cluster, options@[i].options@[j], forced)),
})]
fn visual_best(
    options: &[ClusterOptions],
    forced: Option<(usize, ClassChoice)>,
) -> Option<(f32, Vec<ClassChoice>)> {
    let mut total = 0.0;
    let mut chosen = Vec::with_capacity(options.len());
    let mut group_index = 0usize;
    #[invariant(group_index@ <= options@.len())]
    #[invariant(chosen@.len() == group_index@)]
    #[invariant(forall<i> 0 <= i && i < group_index@ ==> {
        exists<j>
            0 <= j && j < options@[i].options@.len()
            && options@[i].options@[j].class == chosen@[i]
            && option_allowed(options@[i].cluster, options@[i].options@[j], forced)
            && (forall<k>
                0 <= k && k < options@[i].options@.len()
                && option_allowed(options@[i].cluster, options@[i].options@[k], forced)
                ==> !(options@[i].options@[k].score > options@[i].options@[j].score))
    })]
    while group_index < options.len() {
        let group = &options[group_index];
        let mut best: Option<usize> = None;
        let mut option_index = 0usize;
        #[invariant(option_index@ <= group.options@.len())]
        #[invariant(match best {
            Some(best) => {
                best@ < group.options@.len()
                && option_allowed(group.cluster, group.options@[best@], forced)
                && (forall<k>
                    0 <= k && k < option_index@
                    && option_allowed(group.cluster, group.options@[k], forced)
                    ==> !(group.options@[k].score > group.options@[best@].score))
            }
            None => forall<k>
                0 <= k && k < option_index@
                ==> !option_allowed(group.cluster, group.options@[k], forced),
        })]
        while option_index < group.options.len() {
            let choice = &group.options[option_index];
            let blocked = match forced {
                Some((cluster, class)) => cluster == group.cluster && class != choice.class,
                None => false,
            };
            if !blocked {
                let take = match best {
                    None => true,
                    Some(best_index) => choice.score > group.options[best_index].score,
                };
                if take {
                    best = Some(option_index);
                }
            }
            option_index += 1;
        }
        let best_index = best?;
        let best = &group.options[best_index];
        total += best.score;
        chosen.push(best.class);
        group_index += 1;
    }
    Some((total, chosen))
}

/// Which option a state of the dynamic program came from.
#[derive(Clone, Copy)]
struct Back {
    option: u8,
    previous_had_box: bool,
}
