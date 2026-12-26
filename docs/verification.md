# Formal verification with Creusot

`cargo creusot` verifies the contract-annotated subset of `sokovision-core`.
Cargo builds without Creusot use the proc-macros from `creusot-std` as
no-ops, so Windows (and any platform without the Creusot/Why3 toolchain) only
needs the normal Rust toolchain. The Linux workflow
`.github/workflows/creusot.yml` installs Creusot v0.16.0 and proves the
contracts.

Run locally with:

```sh
cargo creusot --no-cache -j 2 -p sokovision-core -- --locked
```

## Verified properties

The following functions are proved by `cargo creusot`:

- **Board / XSB (`board.rs`)**
  - `Cell::symbol`, `Cell::from_symbol`: full mapping for every cell symbol and
    character; XSB round-trip for all cell values.
  - `Board::new`: `Ok` implies a non-empty rectangular board whose cells are
    preserved exactly; `Err` implies empty rows or a row width mismatch.
  - `Board::width`, `height`, `is_empty`, `get`: exact length and bounds
    semantics.
  - `Board::unknown_cells`: the returned vector is exactly the strictly sorted
    row-major list of unresolved cells.
  - `Board::to_xsb`: `Ok` iff no cell is unresolved; on error, the reported
    row/column is exactly the first unresolved cell in row-major order.
- **Geometry / image bounds (`geometry.rs`)**
  - `PixelRect::new`, `right`, `bottom`, `is_empty`, `inset`: exact integer
    geometry including saturating bounds and inset margin arithmetic.
  - `PixelRect::validate_inside`: a non-empty rectangle is accepted iff it lies
    completely inside the image, with a documentable no-overflow precondition
    for `inset`.
  - `Grid::new`: field assignment.
- **Union-find (`infer/set.rs`)**
  - `DisjointSet::new`: initializes the identity parent array.
  - `find`: given in-range indices and bounded parent entries, returns an
    in-range root, preserves length/bounds, and satisfies `parent[result] ==
    result`.
  - `union`: preserves length and in-range parent entries.
- **Wall corners (`infer/wall.rs`)**
  - `corners`: for a rectangular boolean grid, returns the same shape and each
    cell equals the exact logic predicate "non-wall with two perpendicular wall
    neighbours"; boundary neighbours are treated as non-walls.
- **Cluster enclosure (`infer/cluster.rs`)**
  - `enclosure_count` and `reach`: for rectangular grids, in-bounds cluster
    cells and nonzero dimensions, no index panic occurs; the result is bounded
    by the number of non-cluster valid cells and is zero when the interior is
    empty. BFS queue entries stay in bounds.
- **Constraint solver (`infer/solve.rs`)**
  - `visual_best`: every returned choice matches an allowed option of its
    group, respects a forced class, and no allowed option has a strictly
    greater score under the implemented `>` comparison.
  - `solve` / `solve_valid`: under option-count, unique-class and magnitude
    preconditions reflecting inference invariants, a successful valid read
    returns one allowed class per group, respects the forced class, and
    witnesses an exact prefix sum of option differences equal to
    `-player_on_goal` together with at least one box. The prefix witness and
    box condition are non-recursive logic predicates; `solution_valid`
    validates the reconstructed assignment.

## Trust boundary and assumptions

- No `#[trusted]` annotations or admitted `proof_assert!` are added by this
  project.
- `specs.rs` adds external specifications for `String::new`,
  `with_capacity`, `push` and `push_str`. These are standard-library trust
  assumptions analogous to `creusot-std`'s own `extern_spec` entries.
- Contracts are partial correctness properties: loops are not marked
  `#[check(terminates)]` and no loop `#[variant]` is supplied, so termination
  is not proved. In particular `DisjointSet::find` termination relies on the
  union-find acyclicity invariant, which is not encoded as a type invariant.
- `enclosure_count`'s specification proves the safety/bounds properties above,
  not a full equivalence between its BFS traversal and a logical graph
  reachability predicate.
- Solver inputs are constrained by `MAX_BOARD_AXIS`-derived bounds
  (`MAX_BOARD_AXIS^2` options and difference magnitudes, at most four options
  per group, unique classes per group). These match what inference constructs,
  but `infer::build` itself is excluded from verification because it uses
  floating-point features and image-derived statistics.
- Floating-point grid detection, feature extraction, clustering statistics,
  classification confidence, skin matching and all image-crate calls are not
  verified. Their code is untouched in normal builds and gated out of the
  Creusot-only compilation path (`cfg(not(creusot))`), because Creusot 0.16
  rejects integer/float casts and several iterator/serde constructs used there.
  Solver score optimality is likewise not proved, and `f32` comparison
  semantics are only covered through the `visual_best` specification.
- `Board::from_xsb`, `Board::trimmed`, `Detect`/`Grid` floating-point fitting,
  and the content of `Board::to_xsb_lossy` (which is only proved panic-free,
  with a trivial postcondition) are not functionally verified.
- `Board::cells` remains a public field for API compatibility, so
  rectangularity is an invariant of `Board::new` rather than a global type
  invariant over every possible `Board` value.
- External `soukoban` validation, serde serialization, image decoding and
  screenshot recognition accuracy are outside the proof. No structural proof
  is claimed to imply visual recognition correctness.

## Normal-build erasure

Contracts and lifecycle attributes are compiled away by `creusot-std`'s dummy
proc-macros; logic functions disappear in ordinary builds. Conditional derives
and helpers (`cfg(not(creusot))`) keep serde/Debug/formatting and the full
image-processing pipeline available to normal builds while allowing the
Creusot build to compile and verify only the modeled subset.
