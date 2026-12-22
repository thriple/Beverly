# Tessera: jobs for the nightly runs

This branch (`tessera`) holds Tessera, Beverly's virtual-geometry plugin: a fork of Bevy 0.20.1's meshlet renderer plus Beverly's own parts. The research and decisions are in `docs/tessera.md`; read it first. The roadmap entry is `tessera` in `editor/features.json`.

Each night a scheduled run starts a fresh session. It does **one** job from the list below (or one clear part of a big job), reports what it did, and stops. Interactive sessions review the work, answer the questions at the bottom, and merge finished parts into main.

## Rules for unattended runs
1. **Branch only.** Work on `tessera`; push only to it.
   - Never push to `main`, never force-push, and never put `[release]` in a commit message.
   - Pushes here don't start Windows builds: the workflow builds main only.
2. **Start of a run:**
   1. Run `git fetch origin`, check out `tessera`, then `git merge origin/main`.
   2. If the merge conflicts, abort it, write the conflict under *Questions for the user*, and stop. In `editor/features.json`, take main's version, then re-apply only the `tessera` entry's note.
3. **Pick the first job below that is not ✅ done and not ⏸ waiting.** Do that job only.
   - If it is too big for one run, do a clear part of it and mark it 🔶 with what's left.
   - Don't start a second job in the same run. Each run should use only part of a usage window.
4. **No taste calls.** If the work needs a decision about how something looks, feels, is worded or is set up for the user, don't guess. Write the question under *Questions for the user*, mark the job ⏸, and move to the next job, or stop if there is none.
   - Engine API shapes that only code sees are fine to decide. Explain them in the run log.
5. **Leave the wiring in place.** When a job needs something that main hasn't built yet, build this side behind clean seams and write what main must call or provide under *Wiring main needs*:
   - `GpuCaps` is built on main (`editor/src/gpu.rs`); read it, don't make another
   - split meshes from `models-split`
   - raster hooks from `shaders`
   - the cache directory from `bake-cache`
   - the SMAA swap is built on main (editor and player cameras on `Msaa::Off` + SMAA)
6. **Keep main's behaviour.** With the `tessera` feature off, the editor must build and behave exactly as on main. Every run checks:
   - `cd editor && CARGO_INCREMENTAL=0 cargo build && cargo test` (feature off)
   - the same with `--features tessera`, once that feature exists
   - `DISPLAY=:99 BEVERLY_LITE=1 tools/run-tests.sh` under Xvfb: `Xvfb :99 -screen 0 1600x960x24 &`
7. **Disk:** if space runs low, delete `editor/target/debug/incremental` and stale `deps`. Never delete source.
8. **Roadmap:** edit only the `tessera` entry's `note` in `editor/features.json`. Don't run `tools/roadmap.py`; main does that after merging.
9. **End of a run:**
   1. Add an entry to *Run log*: the date (Guam time), the job, what changed, tests run and their results, numbers measured, and anything that only the user's RTX card can check.
   2. Commit with a plain message (no `[release]`) and the usual co-author lines, then push the branch.
10. Follow `CLAUDE.md`, except that this branch is the agreed exception to "main only". Never put model names or ids in files.
11. **Bevy's files keep Bevy's shape (user, 2026-11-20).** Don't split or reorganise files in `crates/bevy_pbr`, even past
    CLAUDE.md's size limits, so they stay easy to compare with upstream. The size rule applies to `crates/tessera` and the editor.

## Layout
- `editor/Cargo.toml` gets `[patch.crates-io] bevy_pbr = { path = "../crates/bevy_pbr" }`.
  - `crates/bevy_pbr` is Bevy 0.20.1's `bevy_pbr`, vendored. Its **first commit is the untouched copy**, so every later change shows as a diff.
  - It keeps Bevy's licence files (MIT / Apache-2.0).
  - With the feature off it must behave exactly like upstream.
- `crates/tessera`: Beverly's side, with no dependency on the editor crate:
  - the GPU capability probe
  - baking (mesh to cluster hierarchy, with the cache key)
  - a test-mesh generator
  - glue the editor calls
- The editor's `tessera` Cargo feature turns on Bevy's `meshlet` / `meshlet_processor` features and `tessera`. It is off by default.

## Jobs (in order; each depends only on the ones above it)

1. ✅ **Vendor and build.** (2026-11-20)
   - Vendor `bevy_pbr-0.20.1` into `crates/bevy_pbr`, untouched, in its own commit. Add the patch and the `tessera` feature, and make both builds pass.
   - Fill in `crates/tessera` (a crate named `tessera`) with a procedural dense test mesh (a displaced, subdivided sphere; about 1 M triangles; seeded; no third-party assets).
   - **Check the GPU here:** can lavapipe (Mesa's software Vulkan, `/usr/share/vulkan/icd.d/lvp_icd.json`) provide the six features (`docs/tessera.md`)?
     - Main's `gpu-setup` already found that lavapipe reports all six (`beverly::gpu::GpuCaps::virtual_geometry()` is true here; the editor logs `Graphics card: ...`). Confirm it with that, no separate check program.
     - Since they are there, render the test mesh with Bevy's meshlet path off-screen and save a screenshot.
     - Record the answer at the top of *Run log* as **GPU-testable here: yes/no**. Later jobs use it to decide what they can check themselves.
2. ✅ **No exit on a missing feature.** (2026-11-21)
   - In the fork, replace the `exit(1)`s (`mod.rs` feature check, MSAA check) with a disabled state that leaves the app running.
   - Limit the MSAA check to views that actually draw virtual geometry.
   - Use main's `beverly::gpu::GpuCaps` (`editor/src/gpu.rs`: probed before the app is built, Vulkan chosen when it can run virtual geometry, the renderer pinned to that adapter). Don't add a second probe.
     - The `tessera` crate can't depend on the editor, so the editor passes what it needs in (e.g. a `bool` or the `WgpuFeatures`) when it adds the plugin; turn the plugin's parts on or off from that.
     - If Tessera needs more from the card (mesh shaders, ray query, limits), add a method on `GpuCaps` in `gpu.rs` on this branch, and note it under *Wiring main needs* so main takes the same change when it merges.
3. ✅ **Bug fixes** (the list in `docs/tessera.md`): the five below done 2026-11-22, the fill rule 2026-11-23.
   - the prepass and deferred material bind group 2 → 3
   - `unclipped_depth` on the directional-shadow pipeline
   - `DEFERRED_PREPASS` carrying over in the prepass loop (confirm first)
   - the stale imports in the raster shaders
   - the cluster-slot cost in the doc comment

   One commit per fix, each message saying why. A top-left fill rule in fixed point for the software rasterizer, if GPU-testable here; otherwise ⏸ with a note.
4. ✅ **Baking library** (`tessera::bake`): (2026-11-25)
   - Any Bevy `Mesh` (a glTF primitive) to `MeshletMesh`. Fill in missing normals (smooth by angle) and UVs (zero), drop extra attributes, weld and index.
   - The cache is main's, already built (`editor/src/bake.rs`: `Bakes`, `bake::key(kind, parts)`, the folder from `Bakes::default_root()`; exports carry the entries they used). Don't make a cache folder or a hash of your own: `tessera::bake` turns a mesh into bytes (and bytes back into a `MeshletMesh`) and names the `kind` ("meshlet") and the key `parts` (source bytes, bake settings, format version); the editor-side glue stores them with `Bakes`. `vg-bake` may use a plain temp folder.
   - Keep the coarsest level of the cluster hierarchy reachable as an ordinary mesh (`proxy_mesh`): main's `realtime-gi` (ray tracing against a proxy, as Nanite does) and `backdrops` (a far, low-poly stand-in) both want it.
   - A `vg-bake` binary that bakes the test mesh and prints time, output bytes and bytes per triangle.
   - Tests: the result is the same every time (or say why not), a save/load round trip, a wrong-version file is rejected.
5. ✅ **Instances by change.** (2026-11-20, in an interactive session ahead of order, at the user's request)
   - Rewrite the fork's `InstanceManager` so it updates only what changed, and cache the per-view bind groups (both are Bevy TODOs).
   - Add a headless benchmark with 10k and 100k instances, and record the CPU time per frame before and after.
6. ✅ **More of the material.** Texture tiling 2026-11-26, vertex colours 2026-11-27, the second UV set 2026-11-28, each with a screenshot test against the normal renderer.
   - Texture tiling (the UV transform applied to the UVs *and* the analytic derivatives in `visibility_buffer_resolve.wesl`).
   - Vertex colours and a second UV set in the asset format (bump the version).
   - If GPU-testable here: a screenshot test against the normal renderer.
7. ✅ **The 32-bit fallback.** (2026-11-29 to 2026-12-02, in four parts)
   - Part 1, 2026-11-29: the mode, its features, every cluster to the hardware rasterizer.
   - Part 2, 2026-11-30: the main view's hardware raster into 32-bit targets with a real depth test.
   - Part 3, 2026-12-01: everything that reads the picture reads those targets.
   - Part 4, 2026-12-02: nothing 64-bit or subgroup-based is created in fallback; `vg-render ... fallback` runs on a
     device without them.
   - A hardware-only raster path that writes `cluster << 7 | triangle` into an R32Uint target with a normal depth test. It needs no 64-bit atomics, `SHADER_INT64` or `SUBGROUP`.
   - Chosen by `GpuCaps`, and it keeps the DAG LOD and the culling.
   - Test it on lavapipe even if the full path can't run there.
8. ✅ **Raster hooks (programmable raster).** (2026-12-03 to 2026-12-08) In five parts and a leftover:
   - Part 1, done 2026-12-03: the API, raster bins, culling grown by the reach, and hook clusters routed to the
     hardware rasterizer.
   - Part 2, done 2026-12-04: each bin's hardware raster pipelines (main view, shadow views, fallback) run the hooks.
   - Part 3, done 2026-12-05: the main-pass material pass shades the moved surface; masked materials with hooks are
     shaded. (Still not done: the meshlet prepasses and deferred pass with moved vertices; they draw the unmoved
     surface's normals and motion.)
   - Part 4, done 2026-12-06: the hardware clusters are sorted by bin, so each bin's draw covers only its own.
   - Part 5, done 2026-12-07: each bin has its own software rasterizer for its small clusters.
   - Leftover, done 2026-12-08: the meshlet prepasses and deferred pass draw masked materials with hooks, and the
     moved surface (with the hooks shader, as the main pass).
   - A material can supply a WESL vertex-offset function, with its maximum distance for culling, and an alpha-mask function.
   - Clusters are sorted into bins by raster shader; each bin gets its own software and hardware raster pipelines and its own material pass.
   - Keep the hook signatures generic, so main's `shaders` feature can fill them from any project shader. Write the contract under *Wiring main needs*.
8b. ✅ **Deferred lighting of meshlet meshes** (found 2026-12-08, not a part of Bevy's plan here, a bug; fixed 2026-12-09).
    - On a camera with `DeferredPrepass`, a lit meshlet mesh sometimes came out lit by ambient light only. Cause: Bevy
      submits each render system's command buffer in schedule order, but an attachment clears on its first use at
      run time, and the meshlet raster and prepasses had no order against Bevy's prepasses. Depending on the run,
      the deferred prepass copied the view depth for lighting before the meshlet raster wrote it, or cleared the
      meshlet G-buffer. Fixed by ordering them (`meshlet/mod.rs`); checked by `vg-render deferred-lit` and
      `moved-deferred`.
9. ✅ **Streaming** (several runs; done 2026-12-16):
   - Clusters packed into pages by DAG group.
   - The GPU records which groups it wanted but didn't have; the CPU loads those pages and drops pages that weren't used recently.
   - Report memory use against `cluster_buffer_slots`.
   - **Part 1 ✅ (2026-12-10): the page layout at bake time.** `MeshletMesh` has `pages` (coarsest first, whole DAG
     groups, up to `MESHLET_PAGE_BYTES` = 128 KiB on the GPU), `page_dependencies` and `root_pages`; each page is a
     contiguous, word-aligned range of every array; `check_pages()` checks it. Nothing streams yet: the whole mesh
     is still uploaded.
   - **Left, in order:**
     2. ✅ (2026-12-11) Per meshlet, its page and the page of the finer group it was made from
        (`meshlet_page()`), so a stand-in knows whether it must draw in that group's place; a BVH leaf's page is its
        first meshlet's.
     3. GPU residency, in two parts:
        - 3a ✅ (2026-12-12) Upload by page: the BVH, meshlets and cull data stay resident; each page's vertex data
          and indices are their own slices of the GPU buffers, its meshlets rewritten to point at them when it loads;
          the mesh's data stays on the CPU to load pages from. Every page is still loaded.
        - 3b ✅ (2026-12-13) `MeshletPlugin::page_budget`: page data past it isn't loaded (root pages always
          are); a per-meshlet residency flag on the GPU; culling skips groups whose page isn't loaded and draws
          their stand-ins instead (`vg-render stand-ins`).
     4. Feedback and the loader, in two parts:
        - 4a ✅ (2026-12-14) Culling records the pages it needed and didn't have; the CPU reads them back a frame
          or two later and loads them, the pages they depend on first, while they fit in the budget. With a budget
          a mesh starts from its root pages (`vg-render streaming`).
        - 4b ✅ (2026-12-15) Dropping pages: culling stamps when each loaded group was last needed, read back every
          8 frames; when a page doesn't fit, the pages unused for longest are dropped (never a root page, one used
          in the last 30 frames, or one a loaded page depends on) (`vg-render evict`). Job 9 part 4 done.
     5. ✅ (2026-12-16) Memory report against `cluster_buffer_slots` (`MeshletStreamingStats`: page data, the
        meshes' always-resident data, the cluster-slot buffers), `vg-render evict` also checks the view is drawn
        coarser first while its pages stream in, and `vg-bench COUNT BUDGET` numbers.
10. ✅ **Mesh shaders.** (2026-12-17 to 2026-12-22)
    - Find out what wgpu 30 offers (`EXPERIMENTAL_MESH_SHADER` or the current name) on Vulkan and DX12, and write it up.
    - If usable, add a mesh-shader hardware raster path chosen by `GpuCaps`; otherwise ⏸ with the findings.
    - **Part 1 ✅ (2026-12-17): the findings** (`docs/tessera.md`, *Mesh shaders*): usable on Vulkan; Bevy 0.20.1 and
      its WESL already carry it; lavapipe here draws mesh shaders correctly, so the path can be checked here.
    - **The other parts:**
      2. The mesh path for the main view and shadows, in two parts:
         - 2a ✅ (2026-12-22) The full path: `GpuCaps::mesh_shaders` and `MeshletPlugin::mesh_shaders`; one
           128-thread mesh workgroup per large cluster (`visibility_buffer_mesh_raster.wesl`), its grid sized from
           the cluster count by `mesh_raster_dispatch.wesl`, rows as wide as the card allows; `vg-render ... mesh`
           matches the vertex path pixel for pixel in every case.
         - 2b ✅ (2026-12-22) The 32-bit fallback on the mesh path (its ids and depth targets,
           `fragment_fallback`'s outputs); the fallback cases match too.
      3. ✅ (2026-12-22) The raster-hook bins on the mesh path (vertex offset and alpha mask); the hook cases match
         too.
      4. ✅ (2026-12-22) `vg-bench` numbers for both paths (`vg-bench COUNT [fallback] [mesh]`): on lavapipe the mesh
         path is slower; whether it is faster on a real card is still to be measured.

**Waiting on interactive sessions or main** (don't start these):
- Wiring into the editor's cameras (the SMAA swap and `GpuCaps` are built on main).
- Drawing imported models through split meshes (`models-split` is built on main; the wiring is an interactive job).
- Beverly's paint layers inside the material pass (`shaders` is built on main; this part was left to Tessera, user,
  2026-11-25).
- Bake status in Assets and the LOD drawer (the drawer comes with main's `lod`, still planned).
- Anything only the user's RTX card can show.

## Roadmap links (review of 2026-11-20)
Main's roadmap changed shape: every unbuilt feature has a `stage` (the build ladder in `tools/roadmap.py`), and the stage list puts `tessera` in Foundations, the first stage, so main's later stages can count on it. Built on main now: `gpu-setup`, `models-split`, `bake-cache`, `perf-meter` and, since 2026-11-20, change tracking (the level's collections are `Tracked`) and the part hierarchy (parts can be attached to parts and carried by movers). Tessera sees only Bevy entities, so neither touches it, but keep these in mind:
- Parts that are carried by a moving part get their `Transform` written each frame only when it changed (`script::carry`), so `Changed<Transform>`, which job 5's instance manager reads, stays quiet for parts at rest.
- Later features that lean on Tessera, so keep their seams clean:
  - `realtime-gi` needs a proxy mesh (job 4); `virtual-shadows` and `lod` need to know which meshes are virtual geometry and which fall back (classic LOD, impostors); `foliage` wants masked leaves and wind through the raster hooks (job 8; the hooks should do both); `export-hardening` needs one shared player that carries the runtime, with the fallback when the card lacks the features.
  - `budget-readout` and `quality-tiers` will show Tessera's memory (job 9) and pick the path from `GpuCaps` (job 7).
- A real-card baseline is coming from main's `beverly-bench` (a separate download; scenes in `editor/src/bench/scenes.rs`, among them a field of 100k-triangle tiles up to 64 million triangles and a lit town with moving headlights). When a job wants numbers against the normal renderer, build the same field with Tessera, and read `Bench` scenes rather than inventing new ones.
- On a merge conflict in `editor/features.json` keep taking main's version and put back only the `tessera` entry's note (it also carries a `stage` now; leave it as main has it), as the last run did.

## Wiring main needs
(Unattended runs add entries here.)
- **Container set-up (job 1, 2026-11-20):** winit on X11 needs `libxkbcommon-x11-0`, which this container didn't have
  (`vg-render` panicked in `xkbcommon-dl`). The run installed it by hand; since 2026-11-20 the environment's setup
  script installs it (with clang and cmake for METIS).
- **Turning Tessera on in the editor and player (job 2):** add `MeshletPlugin { cluster_buffer_slots, supported:
  caps.virtual_geometry() }`, with `caps` the `GpuCaps` that `gpu::render_plugin` put in the app (as `vg-render` does).
  With `supported` false nothing is added on the render side and meshlet meshes aren't drawn (the fallback is
  later work). No `GpuCaps` change was needed for this job.
- **Baking through main's cache (job 4):** the editor-side glue (not written yet; it belongs with drawing models
  through split meshes) bakes a model's mesh with `tessera::bake::bake(mesh, &BakeSettings::default())` inside
  `Bakes::request(tessera::bake::KIND, key, label, ...)`, where
  `key = bake::key(KIND, &tessera::bake::key_parts(source_bytes, &settings))` (as `vg-bake` does), and reads it back with
  `tessera::bake::load(bytes)` (the `MeshletMesh`) and `tessera::bake::proxy_mesh(bytes)` (the coarsest level as
  an ordinary mesh, for `realtime-gi` and `backdrops`). A `BakeError::Format` or `Bytes` error on reading means the
  entry is from another version: bake again.
- **The 32-bit fallback (job 7, done 2026-12-02):** `MeshletPlugin { .., fallback }` and
  `GpuCaps::virtual_geometry_fallback()` (added to `editor/src/gpu.rs` on this branch, with
  `VIRTUAL_GEOMETRY_FALLBACK`; main takes it when merging). The editor and player should pass
  `supported: caps.virtual_geometry() || caps.virtual_geometry_fallback(), fallback: !caps.virtual_geometry()`.
  - `caps.virtual_geometry()` also asks for Vulkan or Metal. `virtual_geometry_fallback()` asks only for the
    features, so a DirectX 12 card without 64-bit atomics would take the fallback. Bevy's meshlet code was only
    ever tested on Vulkan and Metal, so check the fallback on the user's machine with DirectX 12 before relying on
    it there.
  - The fallback costs more than the full path: every cluster goes through the hardware rasterizer, so many tiny
    triangles are slower, and each main view has three more full-screen 32-bit targets.
- **Raster hooks on virtual geometry (job 8, in progress):** a material says what hooks it has with
  `Material::meshlet_raster_hooks(&self) -> Option<MeshletRasterHooks>` (an `ExtendedMaterial` asks its extension
  first, then its base). `MeshletRasterHooks { shader, vertex_offset: Option<reach>, alpha_mask }` uses main's own
  hook signatures (`editor/src/shader.rs`): `vertex_offset(world, normal, uv) -> vec3<f32>` and
  `alpha_mask(world, uv) -> f32`.
  - **For main's `shaders` feature:** `ShaderLayer` (the extension) should return
    `Some(MeshletRasterHooks { shader: its shader handle, vertex_offset: header.vertex_offset, alpha_mask:
    header.alpha_mask })` when its header declares hooks. The reach should be the same number main already adds to
    ordinary parts' bounds (`grow_bounds`). On virtual geometry the fork grows the bounds itself, divided by the
    instance's smallest scale, so main needs no `Aabb` change there.
  - **The raster stage (settled 2026-12-04, extended 2026-12-05):** for a hooks shader, main
    - puts `bevy::pbr::experimental::meshlet::MESHLET_RASTER_IMPORTS` at the very top of the text (before the
      shader's own imports: WESL wants imports first), and
    - appends `MESHLET_RASTER_STAGE` after its `prelude` (`VERTEX_STAGE`, `PREPASS_FRAGMENT`).
    The imports are conditional and the stage's entry points compile only under the meshlet passes' own flags
    (`MESHLET_RASTER_HOOKS`, `MESHLET_RASTER_HOOKS_MATERIAL`), so main's pipelines don't see them. The imports are
    statements, not paths in the stage, because Bevy finds the libraries (and their constants) a shader needs from
    its import statements only. `vg-render hooks/mask/reach/shadow/moved` build their shaders this way, with main's
    `parse` and `prelude`.
  - **A change main's `shaders` must make (2026-12-05):** the meshlet material pass compiles a hooks shader (to call
    its `vertex_offset`) with `MESHLET_MESH_MATERIAL_PASS` set, where Bevy's ordinary vertex functions don't exist.
    So in `shader.rs`, `VERTEX_STAGE`'s two `beverly_vertex` need `&& !MESHLET_MESH_MATERIAL_PASS` added to their
    `@if` (`@if(!PREPASS_PIPELINE && !MESHLET_MESH_MATERIAL_PASS)` and `@if(PREPASS_PIPELINE &&
    !MESHLET_MESH_MATERIAL_PASS)`). A shader's own main-pass imports and `fragment` need the same (the docs and
    `tests/shaders/assets/shaders/lean.wesl` say `@if(!PREPASS_PIPELINE)` today). `vg-render`'s `hook_shader`
    makes exactly that replacement on main's prelude until main does.
  - **On virtual geometry a material with a vertex offset is shaded by the fork's `meshlet_material_fragment`**
    (in the stage): the standard material's lit look on the moved surface, not the shader's own `fragment`. To
    give such a part its own look there, main's wiring can write a meshlet fragment that calls the stage's
    `meshlet_vertex_output(frag_coord)` (the moved surface) and do what its `fragment` does.
  - While trying `moved` against main's own `ShaderMaterial` in `vg-render`, its ordinary main pass couldn't find
    `beverly_vertex` (with or without the change above). The test compares against a CPU-moved plane instead.
    Whether that comes from how `vg-render` sets the material up (without main's `ShaderPlugin`, with an
    `Assets::insert`ed shader) or from main itself wasn't found out; main's own scripted test (`tests/shaders`)
    passes.
  - The fork compiles the hooks shader with `PREPASS_PIPELINE` set, as the depth passes do. So main's convention
    holds: the shader's main-pass code goes under `@if(!PREPASS_PIPELINE)`. The material is at group 1 there
    (`MATERIAL_BIND_GROUP = 1`), so `setting_*()` read the material's own values.
  - **Limits main must keep in mind:**
    - A material with hooks must not be bindless. Main's `ShaderLayer` isn't, so a `ShaderMaterial` isn't.
    - The meshlet material passes draw only opaque materials, but main gives a cut-out shader `AlphaMode::Mask`.
      Part 3 has to let masked materials with raster hooks through (the raster already did the cutting).
  - The meshlet material pass picks its pipeline by material type, not by each material's shader. So a
    `ShaderMaterial` on virtual geometry draws every instance with one fragment shader until that is keyed per
    material too. That belongs with main's wiring of `shaders` onto split meshes.
- **Mesh shaders (job 10, 2026-12-22):** `MeshletPlugin` has a new field, `mesh_shaders: bool`; main's wiring
  passes `GpuCaps::mesh_shaders()` (added to `editor/src/gpu.rs` on this branch: the card has
  `EXPERIMENTAL_MESH_SHADER`). The plugin also checks the device's mesh limits and draws with the vertex pipeline
  when they don't fit; `MeshletMeshShaders` (render world) says which it is.
  Whether the mesh path is faster is for the RTX card to say (`vg-bench 10000` against `vg-bench 10000 mesh`, columns
  GPU camera and GPU shadows), so main may want to keep it off until then; on lavapipe it is slower.
  `cluster_buffer_slots` must stay at least one row of the mesh grid (65,535 on lavapipe) below the card's
  `max_mesh_workgroup_total_count` (2^22 there), or the vertex pipeline draws, with only a log line: 1<<22 is too many.
  Raster hooks need nothing new from main: `MESHLET_RASTER_STAGE` carries its own mesh stage.
- **The page budget (job 9, 2026-12-13):** `MeshletPlugin` has a new field, `page_budget: Option<u64>` (bytes of
  page data on the GPU; `None` for no limit). With a budget, the pages a view needs stream in and the ones unused
  for longest are dropped (parts 4a and 4b). `MeshletStreamingStats` (a render-world resource) reports the page data
  loaded, what is always resident for the meshes, and the bytes `cluster_buffer_slots` costs (40 a slot: 160 MiB at
  1<<22, more than the test mesh's pages). Both numbers want sizing per card when main wires them. The budget's size, and
  whether it shows in the editor, is for later: `budget-readout` and `quality-tiers` on main's roadmap.
- **Known limit, camera viewports (job 6):** the meshlet passes size their depth targets to a camera's viewport but
  draw into the whole render target, so a camera with a `viewport` smaller than its target fails wgpu validation
  ("attachments have differing sizes") in `meshlet_main_opaque_pass`. Beverly's cameras don't use viewports today;
  a split view or picture-in-picture would need this fixed in the fork first, or render to its own image as
  `vg-render tiling` does.
- **Merging job 1 into main:** `editor/Cargo.toml` gains the `[patch.crates-io] bevy_pbr` (path `../crates/bevy_pbr`),
  the off-by-default `tessera` feature, the optional `tessera` dependency (`../crates/tessera`) and the `vg-render`
  binary (`required-features = ["tessera"]`, so default builds and the release zip don't contain it). Main's
  `.github/workflows/windows.yml` builds without the feature, so nothing there changes.

## Questions for the user
(Unattended runs add questions here. Interactive sessions answer them and remove them.)

## Run log
(Newest first.)

### 2026-12-22 (Guam, third run, asked for by the user): job 10 part 4, speed numbers for both paths ✅ (job 10 done)
- **What changed:** only `vg-bench` (`editor/src/bin/vg-bench.rs`):
  - `fallback` and `mesh` arguments; it fails if mesh shaders were asked for and not used.
  - Two columns with the card's own time (`RenderDiagnosticsPlugin`) for culling and rasterizing the camera's view and
    the sun's four shadow views, and a fourth phase, `close up`, with the camera among the copies (large clusters).
  - Pipelines compile before measuring. 1920x1080 with 2048 shadow maps on a real card; 640x360 with 512 on a software
    one, where a full-size frame takes most of a second. So the frame times don't compare with earlier entries'.
- **Found:** the first `mesh` runs drew with the vertex pipeline: 1<<22 cluster slots leave no room for the grid's last
  row under the card's 2^22 workgroups a draw. The benchmark now has 65,536 fewer; see *Wiring main needs*.
- **Numbers** (`vg-bench 1000`, lavapipe, ms of card time per frame, the median of three alternating rounds):

  | | camera, vertex | camera, mesh | shadows, vertex | shadows, mesh |
  |---|---|---|---|---|
  | full path, static | 21.2 | 21.1 | 122.4 | 156.1 |
  | full path, close up | 30.9 | 34.2 | 92.0 | 92.0 |
  | fallback, static | 48.0 | 68.0 | 118.9 | 150.2 |
  | fallback, close up | 18.9 | 24.7 | 129.2 | 164.7 |

  On lavapipe the mesh path is never faster, and up to about 40% slower. It draws on the processor, so this says
  nothing about a real card. The meshlet systems' CPU time is the same both ways (0.6 to 0.8 ms).
- **Only the RTX card can show:** whether the mesh path is faster, and so whether main turns it on.
- **Checks:** `vg-bench` builds and all 12 runs exit 0, the mesh ones with mesh shaders in use. Nothing else changed
  since the second run's checks, so those weren't repeated.

### 2026-12-22 (Guam, second run, asked for by the user): job 10 parts 2b and 3, the fallback and the hook bins 🔶
- **Two parts in one run:** the user asked for the next two.
- **Merge:** nothing new on main.
- **Part 2b, the fallback** (`crates/bevy_pbr/src/meshlet/`): the main view's mesh pipeline gets the fallback's two
  R32Uint targets, depth test and fragment entry (`fragment_fallback`), as the vertex path's; its shadow views were
  already the same. The start-up check no longer turns mesh shaders off there.
- **Part 3, the hook bins:**
  - `MESHLET_RASTER_STAGE` has a mesh entry in place of its vertex one (`MESHLET_RASTER_MESH`): one workgroup per
    cluster of the bin, the vertex offset once per vertex, the alpha mask per pixel as before.
  - `raster_bins.wesl` writes each bin's draw arguments as a mesh grid (the first three words; the fourth stays the
    bin's start), and each bin's start and count after the software ones, so the grid's overhang can be skipped. No
    new buffers or bindings.
  - `material.rs`: on a card with mesh shaders, a material's bindings that the vertex stage sees are visible to the
    mesh stage too (Bevy leaves it out), so a vertex offset can read the material's settings.
- **API decisions (engine only):** a hooks shader needs no change: the `enable` line sits in `raster_hooks.wesl`, and
  WESL carries it into the shader the stage is appended to.
- **Proofs:** with the hook bins' mesh stage given an empty bin, the fallback's `hooks`, `mask`, `reach`, `bins`,
  `deferred` and `shadow` fail, and on the full path `moved` and `shadow` do (the other full-path hook cases have only
  small clusters, which the software raster draws; the alpha mask in a full-path main view's mesh draw is so only
  covered through the fallback's and the shadows'). With rows of 3 workgroups `hooks`, `bins` and `mask` still match
  exactly on both. Without the material visibility, `reach` fails validation.
- **Checks:** all 71 `vg-render` cases pass: 20 on the full path, 17 in the fallback, and those 17 again on each with
  mesh shaders. Where there is a vertex-path picture to compare with, the mesh-shader one matches it exactly. The only
  errors logged are the messages `msaa` and `device` are there to cause. The editor builds with the feature on and off,
  128 tests each way; Tessera's 12, the fork's 1 and all 31 test projects pass. All on the software card, no real GPU.

### 2026-12-22 (Guam): job 10 part 2a, the mesh-shader raster on the full path 🔶
- **Missed nights:** the runs of 2026-12-19, -20 and -21 (Guam) didn't happen: their scheduled prompts reached this
  session only tonight, all at once (the session wasn't running). Tonight did one run, as the rules say; the
  container was new, so everything was fetched and built from cold.
- **Merge:** nothing new on main.
- **Split:** part 2 is now 2a (this: the full path's main view and shadows) and 2b (the 32-bit fallback).
- **What changed** (`crates/bevy_pbr/src/meshlet/`):
  - `visibility_buffer_mesh_raster.wesl` (new): one 128-thread mesh workgroup per large cluster; each thread
    transforms up to two of its vertices and writes one of its triangles, with `cluster << 7 | triangle` as a
    per-primitive value; the fragment entries write the visibility buffer exactly as the vertex path's do. Clusters
    of instances with raster hooks write nothing (their bins draw them, still with the vertex pipeline: part 3).
  - `mesh_raster_dispatch.wesl` (new): before each raster pass's draw, turns the hardware cluster count into the
    mesh grid: rows as wide as `max_mesh_workgroups_per_dimension`, as many as needed, and the count, which the
    mesh shader uses to skip the last row's overhang. A 17th per-view buffer holds it; it is read as the indirect
    draw and, read-only, at binding 15 of the raster bind groups.
  - `MeshletPlugin::mesh_shaders` and `MeshletMeshShaders`: at startup the device is checked for
    `EXPERIMENTAL_MESH_SHADER` and the limits (256 vertices and 128 primitives out, 128 threads, and room for the
    cluster slots in one grid); otherwise, and in the fallback, the vertex pipeline draws, with a log line.
  - `pipelines.rs`: with mesh shaders the three hardware raster pipelines (main, shadow, unclipped shadow) are
    mesh pipelines, under the same ids, so the raster node only changes its draw call. The raster bind group
    layouts add the mesh stage only then.
  - `editor/src/gpu.rs`: `GpuCaps::mesh_shaders()`. `vg-render`: a last argument `mesh`; it fails if mesh shaders
    didn't draw, and `mesh-NAME.png` must match `NAME.png` (the vertex path's picture) exactly.
- **API decisions (engine only):** the grid is sized on the GPU by a one-thread pass, as Bevy's own 1D-to-2D remap
  of the software dispatch is; no task stage (one cluster per mesh workgroup needs none). WESL takes the
  `enable wgpu_mesh_shader` directive after its imports, not before.
- **Proofs:** with the mesh shader writing no triangles, `mesh-draw` lost 37,752 of its 236,802 drawn pixels (the
  large clusters), so the mesh path is what draws them; with rows of only 7 workgroups (so every pass draws in
  many rows, as past 65,535 clusters), `mesh-draw` still matched the vertex path exactly (0.0).
- **Checks:** every vg-render case passes on the vertex path (20), on the mesh path (17; the 11 cases with a reference picture match it exactly and say the mesh shaders drew the large clusters; the six compared with an ordinary mesh stay within their limits) and on the fallback (17). The editor builds and tests with the feature off and on (128 tests each), tessera's crate tests 12, the fork's unit test 1, run-tests.sh 31 pass, 0 fail.

### 2026-12-17 (Guam): job 10 part 1, what wgpu offers for mesh shaders 🔶
- **Merge:** nothing new on main.
- **What changed:** no code. The findings are in `docs/tessera.md` (*Mesh shaders*); job 10 now has parts 2–4.
- **How it was found:** wgpu 30.0.1's, naga's, wesl 0.6.0's and bevy_render 0.20.1's sources, wgpu's mesh-shading
  spec (`docs/api-specs/mesh_shading.md` at v30.0.1), and a throwaway probe built against wgpu 30.0.1 (not
  committed): a mesh-shader triangle with and without a task stage, and 1,024 workgroups of 64 threads each
  writing an 8x8 vertex tile (98 triangles) in parallel with a barrier, checked pixel by pixel, 20 times.
- **Results (lavapipe, Mesa 25.2.8):** `EXPERIMENTAL_MESH_SHADER` is there; limits 256 vertices, 256 primitives,
  1,024 threads a workgroup, 16 KiB payload, 2^22 workgroups a draw. The triangle drew 1,682 of 4,096 pixels both
  ways (about 1,660 expected); the tiles had all 65,536 pixels right in all 20 runs, compiled straight and through
  WESL with Bevy's options. Without wesl's `naga-ext` feature WESL rejects the mesh built-ins, but Bevy turns it on.
- **For the RTX card:** whether the mesh path is faster than the vertex path there, once part 2 exists.
- **Checks:** the editor builds and tests pass with `tessera` off and on (128 each); `tools/run-tests.sh` passes
  (31). The `vg-render` cases weren't rerun: no code changed since last night's run, which passed them all.

### 2026-12-16 (Guam): job 9 part 5, the memory report ✅ (job 9 done)
- **Merge:** nothing new on main.
- **What changed:**
  - `MeshletStreamingStats` (`crates/bevy_pbr/src/meshlet/streaming.rs`) gains `resident_bytes` (every mesh's BVH,
    meshlets, cull data, residency and use stamps: always on the GPU, growing with the meshes, not the budget) and
    `cluster_slot_bytes` (the cull queues and the raster hooks' cluster lists, sized by `cluster_buffer_slots`: 40
    bytes a slot, fixed at start). `ResourceManager::cluster_slot_bytes()` and the mesh manager's
    `streaming_stats()` supply them.
  - `vg-render`: the streaming cases print the whole report; `evict` now also shoots every 2nd frame for 30 frames
    after the turn, and one of those must differ from `draw` by more than 0.1 per channel (the side now facing the
    camera drawn coarser while its pages stream in), besides matching `draw` once settled.
  - `vg-bench COUNT BUDGET` streams with a page budget and ends with the report.
- **API decisions (engine only):** the report is the existing stats resource, filled every frame; the cluster-slot
  bytes count only the buffers sized by the slots (the per-view targets and instance buffers are not).
- **Numbers** (lavapipe):
  - `vg-render` (the 1.31 M-triangle mesh, 1<<16 slots): everything loaded is 51.63 MiB of page data in 281 pages;
    under `evict`'s 6.9 MB budget 6,881,952 bytes in 36 pages, 2 dropped. Always resident: 2,097,712 bytes for the
    mesh and 2,621,440 for the cluster slots.
  - After `evict`'s turn every shot in the 30 frames measured was 0.64 per channel from `draw` (coarser), and the
    settled picture 0.0. Pages arrive slowly there: a page used in the last 30 frames can't be dropped, so the near
    side's pages wait for the far side's to age out. Fine for a test; on a real camera turning fast it would show
    as a short blur, worth watching on the RTX card.
  - `vg-bench 1000` (1<<22 slots), budget none and 0: the same CPU times (static 0.27 / 0.29 ms, 1% moving 0.34 /
    0.36, 1% replaced 0.40 / 0.40 ms per frame), because its small mesh is a single page (51,708 bytes) that is
    always loaded. 2,424 bytes resident for the mesh, **160 MiB for the cluster slots**: at 1<<22 slots the slot
    buffers outweigh everything else by far, so the slot count is the first memory setting to size per card.
  - Proof: with no page budget, `evict`'s shots after the turn are all 0.00 from `draw` and the case fails.
- **Checks:** every `vg-render` case passes, full and fallback; the editor builds and tests pass with `tessera` off
  and on (128 each); the tessera crate's tests (12) and the fork's unit test (1) pass; `tools/run-tests.sh` passes
  (31). (`evict` first failed in the full run because the proof's no-budget build of `vg-render` was still the binary;
  rebuilt from the restored source, it passes on both paths with the numbers above.)

**GPU-testable here: yes.** Lavapipe (`llvmpipe (LLVM 20.1.2, 256 bits)`, Vulkan, Cpu) has all six features
(`GpuCaps::virtual_geometry()` true, the editor's `Graphics card:` log says `virtual geometry: yes`) and really draws
Bevy's meshlet path: `vg-render` saves a lit, shadowed picture of the test mesh. Slowly, so it is a correctness check,
not a speed one.

### 2026-12-15 (Guam): job 9 part 4b, dropping the pages unused for longest 🔶
- **Merge:** nothing new on main.
- **What changed** (`crates/bevy_pbr/src/meshlet/`):
  - The request list's header is now `[count, frame]`: prepare writes the frame number with the empty count.
    `cull_bvh.wesl` stamps it on the first meshlet of each loaded group it needs, in `meshlet_usage` (a new buffer
    in step with the meshlets, bound last in the BVH culling passes; frame numbers, so it never needs clearing).
  - `streaming.rs`: while there is a budget, every 8 frames (`USAGE_EVERY`) the raster node also copies the usage
    buffer into a readback buffer (as big as the usage buffer is then). The manager takes it before the requests
    (`note_meshlet_usage`: each page's last use is the latest stamp among its meshlets).
  - `MeshletMeshManager`: when a requested page doesn't fit, `drop_least_used` drops, from any mesh, the loaded
    page unused for longest that may go: not a root page, not used in the last 30 frames (`RECENT_FRAMES`, so the
    pages a view needs don't push each other out), no loaded page depending on it, and not one the page being
    loaded depends on. Repeats until it fits; if nothing may go, the page waits. Every mesh it changed gets its
    flags written again. A page loaded counts as used then.
  - `MeshletStreamingStats` (new, exported, a render-world resource): bytes and pages loaded, pages dropped so far.
- **API decisions (engine only):** the recency is a frame stamp per group rather than a per-frame bit, so nothing
  has to be cleared between views or frames. 30 frames and every 8 frames are constants, not settings.
- **Numbers** (lavapipe, the 1.31 M-triangle test mesh, `vg-render`'s camera): all of it is 51.6 MiB of page data
  as uploaded (281 pages); the `draw` view needs 6.37 MiB (35 pages), both sides of the mesh 6.91 MiB.
- **New `vg-render` case `evict`:** the budget is 6,900,000 bytes, enough for one side at full detail but not both.
  The mesh starts turned away and turns to face the camera at frame 100; it must then look like `draw` (it did,
  0.0 per channel), have dropped pages (2) and stay within the budget (6,881,952 bytes).
  Proof: with `drop_least_used` turned off the case fails: no page dropped, the facing side only partly loaded
  (6,875,244 bytes in 36 pages) and still showing coarser groups (0.64 per channel from `draw`, against 0.0).
- **Checks:** every `vg-render` case passes, full and fallback (including `streaming` and `evict`); the editor
  builds and tests pass with `tessera` off and on (128 each); the tessera crate's tests (12) and the fork's unit
  test (1) pass; `tools/run-tests.sh` passes (31).

### 2026-12-14 (Guam): job 9 part 4a, streaming in the pages a view needs 🔶
- **Merge:** nothing new on main.
- **Split:** part 4 is now 4a (this: asking for pages and loading them) and 4b (dropping the ones unused longest).
- **What changed** (`crates/bevy_pbr/src/meshlet/`):
  - `cull_bvh.wesl`: when a group is needed (in view, its simpler version not good enough) but its page isn't
    loaded, it appends the group's first meshlet (global index) to `meshlet_page_requests` (a count, then up to
    4,095 entries; more are dropped and come again next frame). It does this before the occlusion test, so groups
    hidden behind others are asked for too (simpler; Nanite asks only for visible ones).
  - New `streaming.rs` (Tessera's own): the request buffer and three readback buffers. Each frame's prepare clears
    the count and picks a free readback buffer; each camera's raster node copies the list into it at its end (each
    copy holds everything so far, so the last is complete); `Cleanup` maps it once the frame is submitted, and the
    map callback copies the requests out. A later frame's prepare hands them to the mesh manager.
  - `MeshletMeshManager::request_meshlet_pages`: finds each meshlet's mesh and page, loads the page after the
    pages it depends on (stopping when the budget is full), then rewrites that mesh's residency flags.
  - With a budget, a new mesh now starts from its root pages only (in 3b it filled the budget coarsest first);
    without one, every page still loads at once and nothing is read back.
- **API decisions (engine only):** requests name a group by its first meshlet's global index, so the GPU needs no
  page table; the CPU finds the mesh by the meshlet buffer ranges. The readback follows Bevy's own `gpu_readback`
  (map in `Cleanup`, copy out in the callback) but stays in the render world, where the mesh manager is.
- **New `vg-render` case `streaming`:** `draw` with a 64 MiB budget, starting from the root page; once settled it
  compares itself with `draw.png` beside its picture (when there is one). It matched exactly (0.0 per channel).
  **Proof:** with the requests no longer recorded in `cull_bvh.wesl` (temporarily), `streaming` stayed at the root
  page's stand-ins (234,982 pixels, as `stand-ins`) and failed, 5.87 per channel from `draw`. The file was put back
  from a copy and compared identical.
- **Checks:**
  - `vg-render`: every case, full and `fallback`, all exit 0 with the same numbers as before; `streaming` (new)
    0.0 from `draw` in both
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (12); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-13 (Guam): job 9 part 3b, the page budget and stand-ins 🔶
- **Merge:** nothing new on main.
- **What changed** (`crates/bevy_pbr/src/meshlet/`):
  - `MeshletPlugin::page_budget: Option<u64>`: the bytes of page data (vertex data and indices) the GPU may hold.
    When a mesh arrives its pages load coarsest first until the next doesn't fit (root pages always). A page's
    dependencies are always earlier, so every unloaded page's stand-ins are loaded.
  - The manager writes one flag word per meshlet (`meshlet_residency`, a buffer in step with the meshlets): bit 0,
    its page is loaded; bit 1, it stands in for a finer page that isn't. It is bound last in the BVH and cluster
    culling passes (`bindings.wesl`), and is part of the bind groups' cache key.
  - `cull_bvh.wesl`: a leaf whose group's page isn't loaded is skipped. `cull_clusters.wesl`: a meshlet with bit 1
    draws even when its error would show. The LOD errors only grow from a group to the simpler groups made from it,
    so whenever a group is needed and missing, the group holding its stand-ins is entered and they draw.
  - `loaded_page_bytes()` reports the bytes loaded (for part 5's memory report).
- **API decisions (engine only):** one flag word per meshlet rather than page ids plus a per-page table: the GPU reads
  one word, and the CPU updates the flags when a page comes or goes (it knows each page's stand-ins). The budget
  counts colours and second UVs even for meshes without them, because the manager uploads white and a copy of the
  UVs for those.
- **New `vg-render` case `stand-ins`:** `draw` with a budget of 0, so only the test mesh's root page loads (0.1 MiB
  of 33.4). It drew the coarse version (234,982 pixels against `draw`'s 236,802: the same silhouette, with
  visibly bigger triangles and no holes).
  **Proof:** with the stand-in bit ignored in `cull_clusters.wesl` (temporarily), `stand-ins` drew nothing (0 pixels,
  exit 1). The file was put back from a copy and compared identical.
- **Checks:**
  - `vg-render`: every case, full and `fallback`, all exit 0 with the same numbers as before; `stand-ins` (new)
    drew 234,982 pixels in both
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (12); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-12 (Guam): job 9 part 3a, uploading by page 🔶
- **Merge:** nothing new on main.
- **Split:** part 3 (GPU residency) was too big for one run, so it is now 3a (this) and 3b (the budget, the flags on
  the GPU and culling that draws stand-ins).
- **What changed** (`crates/bevy_pbr/src/meshlet/meshlet_mesh_manager.rs`, `persistent_buffer.rs`):
  - The manager keeps each mesh as a `ResidentMeshletMesh`: the mesh's data (kept on the CPU, to load pages from),
    the always-resident slices (BVH, meshlets, cull data) and, per page, the six slices it is loaded into (positions,
    normals, UVs, colours, second UVs, indices), or `None` while it isn't.
  - `load_page` uploads one page's vertex data and indices, and writes its meshlets again with offsets relative to
    the page, placed where it landed (`PersistentGpuBuffer::queue_write_at`, new: a write over a slice already
    allocated). `remove` frees each loaded page's slices.
  - A mesh still loads all its pages at once, so nothing looks different and memory use is unchanged on the GPU.
    On the CPU, each mesh's data now stays in memory (it was handed to the GPU and dropped before).
- **API decision (engine only):** the "pool" is the existing GPU buffers with their range allocator, not a separate
  fixed-slot buffer: pages differ in how their 128 KiB splits between positions, attributes and indices, so fixed
  slots per buffer would waste space. 3b caps their bytes instead.
- **Proof** (the 281-page test mesh, `vg-render draw`, compared pixel by pixel with the normal picture): loading
  pages in sequence puts each one where its old offsets already pointed, so that alone proves nothing. With the
  pages loaded in reverse order (temporarily), the picture was the same (0 pixels differ by more than 2); in
  reverse order without the per-page rewrite of the meshlets, 266,942 pixels differed. The file was put back from a
  copy.
- **Checks:**
  - `vg-render`: every case, full and `fallback`, all exit 0 with the same numbers as before
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (12); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-11 (Guam): job 9 part 2, each meshlet's pages 🔶
- **Merge:** nothing new on main.
- **What changed** (`crates/bevy_pbr/src/meshlet/from_mesh.rs`, `asset.rs`): `MeshletMesh` gains `meshlet_pages`,
  one `u32` per meshlet: its own page (low 16 bits) and the page of the finer group it was simplified from (high
  16 bits, `MESHLET_NO_PAGE` = 0xFFFF for full-detail meshlets). Read with `meshlet_page(m)`. `check_pages()` now
  also checks that each meshlet's own page is the page its range is in, and that the finer page is its own page or
  depends on it. Bevy's format version is 7 and the bake's `FORMAT_VERSION` 6.
- **API decisions (engine only):**
  - The plan said "per BVH leaf the page of its group, in the leaves' 8 bytes of padding". Those 8 bytes are per
    node, not per child, and a node has 8 children, so they can't hold it. A leaf's page is instead its first
    meshlet's, read from the same per-meshlet array the GPU will need anyway.
  - 16 bits per page index, so a mesh can have at most 65,534 pages (8 GiB on the GPU). The bake stops with a
    clear message past that; no mesh Beverly makes comes near it.
- **Tests:** tessera's `pages_cover_the_mesh_coarsest_first` also checks that the root pages' meshlets are all
  simplified ones, the last page's are all full detail, and every stand-in points at its own or a later page.
  **Proof:** with each meshlet's own page written one too high (temporarily), the test failed with "meshlet 0 is in
  page 0, not 1"; the file was put back from a copy.
- **Numbers** (`vg-bake`): unchanged from part 1 (281 pages, 95% full, 1 root page); the new array is 4 bytes per
  meshlet.
- **Checks:**
  - `vg-render`: every case, full and `fallback`, all exit 0 with the same numbers as part 1
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (12); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-10 (Guam): job 9 part 1, streaming pages at bake time 🔶
- **Merge:** nothing new on main.
- **What changed** (`crates/bevy_pbr/src/meshlet/from_mesh.rs`, `asset.rs`):
  - While building the LODs the builder records, per meshlet, the group it was simplified from.
  - The BVH build now also packs groups into pages: coarsest level first, each level in the BVH's own spatial
    order, whole groups only, up to 128 KiB each (measured exactly from each meshlet's compressed size). So a
    page's stand-ins (the simpler meshlets made from its groups) are always in it or an earlier page, and the first
    pages hold the coarsest level.
  - Meshlets, their cull data, vertex data and indices are laid out page by page (the position bitstream and the
    indices padded to whole words at page edges, so a page can be copied into a GPU pool as is).
  - `MeshletMesh` gains `pages`, `page_dependencies`, `root_pages`, `page_bytes()` and `check_pages()` (pages cover
    every array in order, start on words, depend only on earlier pages, and no BVH leaf's group spans two pages).
    Bevy's format version is 6 and the bake's `FORMAT_VERSION` 5, so old bakes are made again.
- **API decisions (engine only):** the page size is a constant, `MESHLET_PAGE_BYTES` (128 KiB, Nanite's size),
  not a setting. Root pages are counted from the front rather than flagged, since they always come first.
- **Numbers** (`vg-bake`, the 1.31 M-triangle test mesh): 281 pages, 95% full on average; 1 root page (0.1 MiB of
  33.4 MiB on the GPU) draws the whole mesh at its coarsest (78 triangles); at most 8 dependencies per page. Baking
  took 28.8 s (23 s at job 4): the exact sizes are measured by compressing every meshlet an extra time. Cheap
  next to the simplification, but it shows.
- **Tests:** tessera's new `pages_cover_the_mesh_coarsest_first` (`check_pages`, root pages need nothing, every
  other page needs a stand-in page, no page over the budget, three in four at least 75% full); `vg-bake` runs
  `check_pages` too. Rendering doesn't use pages yet, so every `vg-render` case must look as before.
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, moved (0.03), bins, deferred, tiling (0.77), colors
    (0.05), uv1 (0.44), unsupported, msaa, device, deferred-lit (0.00), moved-deferred (0.03), and all of draw to
    moved-deferred again with `fallback` (the same numbers as before the new layout), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (12, run from `editor/` with `--manifest-path`: the crate's own folder has no
    toolchain file and picks an older Rust); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-09 (Guam): job 8b, deferred lighting of meshlet meshes ✅
- **Merge:** nothing new on main.
- **The bug was a race, not lighting maths.** Bevy 0.20 records each render system's commands separately and submits
  them in schedule order, while a texture attachment clears on whichever pass asks for it first at run time. The
  meshlet passes weren't ordered against Bevy's prepasses, so on a deferred camera, depending on the run:
  - the deferred prepass copied the view depth (which deferred lighting reads positions from) before the meshlet
    raster wrote it, so the plane got ambient light only (a flat grey), or
  - Bevy's prepass cleared the G-buffer after the meshlet pass had drawn into it.
  Upstream has the same orders, so this is likely Bevy's bug too. It was slow to find: what looked like a cause
  (dropping an unused material) only changed the odds.
- **Fix** (`meshlet/mod.rs`): the meshlet raster runs before `early_prepass`, and the meshlet prepass (and so the
  G-buffer pass) after `late_deferred_prepass`.
- **New `vg-render` cases:** `deferred-lit` (`tiling`'s lit plane under a point light on deferred cameras) and
  `moved-deferred` (`moved` on deferred cameras, which also draws the hooks' deferred prepass for the first time).
  Before the fix they failed about one run in two (differences of 35 to 53); after it, 6 runs of each matched
  (0.00 and 0.03).
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, moved (0.03), bins, deferred, tiling (0.77), colors
    (0.05), uv1 (0.44), unsupported, msaa, device, deferred-lit (0.00), moved-deferred (0.03), and all of draw to
    moved-deferred again with `fallback` (the same numbers), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (11); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-08 (Guam): job 8, raster hooks, the leftover ✅ (job 8 done)
- **Merge:** nothing new on main.
- **The leftover (this run):**
  - **A real bug fixed:** `prepare_material_meshlet_meshes_prepass` skipped every material that isn't opaque. Main
    gives a cut-out shader `AlphaMode::Mask`, so on a deferred camera a masked material with hooks drew nothing
    at all. It now lets them through, as the main pass does since part 3.
  - A material whose hooks move vertices gets its own prepass pipeline, built from the hooks shader, with the new
    stage entry `meshlet_prepass_fragment`. It writes the deferred G-buffer (as Bevy's `pbr.wesl`) or the
    normal and motion vector (as Bevy's `meshlet_mesh_material.wesl`) from the moved surface
    (`meshlet_vertex_output`).
  - `MESHLET_RASTER_IMPORTS` gained the prepass io and deferred function imports (under `PREPASS_PIPELINE`), and the
    main-pass `meshlet_material_fragment` is now kept out of the prepasses.
- **Checks of the new path:**
  - **New `deferred` case:** `mask` on a deferred camera, with a deferred, masked material. 0 pixels on the left, 0
    holes, in full and fallback.
  - **Proof:** with the prepass skipping masked materials again (temporarily), `deferred` drew nothing ("holes:
    None", exit 1). The change was put back (the file compared identical afterwards).
  - **A deferred `moved` comparison was tried and dropped:** the meshlet half came out almost black. A plain
    `StandardMaterial` without hooks does the same, so deferred lighting of lit meshlet meshes is broken on its
    own. That is new job 8b. Until it is fixed, the moved prepass is checked only as far as its pipeline building
    without a shader error on a deferred camera; the normal and motion-vector branch isn't drawn by any test.
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, moved (0.03), bins, deferred, tiling (0.77), colors
    (0.05), uv1 (0.44), unsupported, msaa, device, and all of draw to uv1 again with `fallback` (the same numbers),
    all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (11); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)

### 2026-12-07 (Guam): job 8, raster hooks, part 5 of 5 🔶 (one leftover)
- **Merge:** nothing new on main.
- **Part 5 (this run):** the small clusters of instances with raster hooks go back to the software rasterizer,
  each bin with its own.
  - **Routing:** `cull_clusters` sends hook clusters by size, as Bevy does for the rest (not in the fallback),
    and counts the software ones per bin too (`BIN_SLOTS` on in the count buffer). They take software slots, so
    the ids in the visibility buffer stay slots and resolve is unchanged. Bevy's own software rasterizer skips
    them, as its hardware one already did.
  - **Sorting:** `raster_bins.wesl` sorts them as it sorts the hardware ones. `bin_offsets` also writes each
    bin's software range and dispatch (2D past 32768 clusters), reading Bevy's software count (from the 2D-remapped
    count when `remap_1d_to_2d_dispatch` remapped it). `bin_scatter` walks both lists.
  - **The rasterizer** (`meshlet_raster_software` in the stage; helpers `hook_sw_*` in `raster_hooks.wesl`): one
    workgroup per cluster, as Bevy's.
    - The vertices are loaded and `vertex_offset` moves each; their screen position, world position and UV go
      into workgroup memory.
    - Then one thread per triangle runs the same fixed-point edge test and top-left rule as Bevy's (job 3), over
      the triangle's bounding box (clusters here are at most 64 pixels across). At each covered pixel it works
      out the barycentrics, calls `alpha_mask` with the interpolated world position and UV, and writes the
      visibility buffer (64-bit with ids in the main view, depth in shadow views).
    - Bevy's scanline shortcut is left out: a bounding-box loop is simpler and the clusters are small.
  - **Pipelines:** each bin gets two compute pipelines (main view, shadow view). None in the fallback, which has
    no software rasterizer. The material's bind group is bound at group 1, as for the hardware ones; Bevy's
    material layouts are visible to compute too.
- **Checks of the new path:** the test grids are all small clusters, so hooks, mask, reach, bins and shadow now
  go through the bins' software rasterizers and all pass as before (0 holes; mask 0 on the left; bins 0
  outside; shadow 0 on the left, 17152 on the right). `moved`'s plane is in larger clusters and still matches
  (0.03).
  - **Proof that the software path draws them:** with the hooks' hardware stage made to draw nothing
    (temporarily), mask, reach and bins still passed whole. Their clusters were all cut, moved and drawn by the
    bins' software rasterizers.
    - `shadow` then showed no shadow at all: in the light's view the grid's clusters are bigger than 64 pixels,
      so they go to hardware. So the shadow-view software pipeline compiles (no shader error was logged) but no
      test draws with it yet.
    - The change was put back.
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, moved (0.03), bins, tiling (0.77), colors (0.05), uv1
    (0.44), unsupported, msaa, device, and all of draw to uv1 again with `fallback` (the same numbers), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (11); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)
- **Only the user's machine can show:** whether the bins' software rasterizer is as fast as Bevy's for small
  clusters there. It has no scanline shortcut and no subgroups; lavapipe can't say.

### 2026-12-06 (Guam): job 8, raster hooks, part 4 of 5 🔶
- **Merge:** nothing new on main.
- **Plan change:** the old part 4 (compacting by bin, plus a software rasterizer per bin) was two clear pieces.
  Compacting is part 4; the software rasterizer is a new part 5.
- **Part 4 (this run):** each bin's hardware raster pipeline now draws only its own clusters (before, every bin
  walked all the hardware clusters and kept its own).
  - `cull_clusters` counts each bin's hardware clusters (`meshlet_raster_bin_counts`) as it queues them.
  - A new `raster_bins.wesl` runs before each hardware raster pass, in every view and only when bins exist:
    - `bin_offsets` (one thread) turns the counts into each bin's start, writes each bin's indirect draw (count,
      and first instance = start), resets the counts, and sizes the scatter dispatch.
    - `bin_scatter` writes each hook cluster's slot into `hook_raster_clusters` at its bin's start.
    - Each bin's pipeline then draws its range with `draw_indirect` (instance index = position in the sorted list),
      and its vertex stage reads the cluster slot from there. The ids in the visibility buffer are still the
      cluster slots, so resolve and the material passes are unchanged.
  - **Buffers:** shared by all views, since their passes run one after another. Up to `MAX_RASTER_BINS` (255)
    bins; past that a material draws without its hooks, with a warning. `hook_raster_clusters` is 4 bytes per
    cluster slot.
  - **Two wgpu rules met on the way:** immediates are set after the pipeline. The scatter pass can't have its own
    indirect-dispatch buffer bound for writing, so it gets a second bind group with a stand-in buffer there.
  - Bevy's default hardware pipeline still walks every hardware cluster and skips the hook ones. That's one pass,
    not one per bin.
- **Checks of the new path:**
  - **New `bins` case:** two half-size grids at x = ±0.6, each with its own cut-out material (two bins), each
    cutting its outer half. 0 pixels drawn outside the two inner halves, 0 holes in either, in full and fallback.
  - **Proof that the sort alone is right:** each bin's vertex stage still checks that a cluster is its own, as a
    safety, and that check would hide a bad sort. With it removed (temporarily), `bins` (full and fallback) and
    `shadow` still passed. It was put back.
  - hooks, mask, reach, shadow and moved pass as before (moved 0.03).
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, moved (0.03), bins, tiling (0.77), colors (0.05), uv1
    (0.44), unsupported, msaa, device, and all of draw to uv1 again with `fallback` (the same numbers), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (11); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31)
- **Only the user's machine can show:** how much the sort saves with many hook materials. `vg-bench` has no hook
  materials yet; lavapipe is too slow to measure it meaningfully.

### 2026-12-05 (Guam): job 8, raster hooks, part 3 of 4 🔶
- **Merge:** nothing new on main.
- **Part 3 (this run):** the material pass shades the moved surface.
  - `visibility_buffer_resolve.wesl`: Bevy's `resolve_vertex_output` now calls the new
    `resolve_vertex_output_offset(frag_coord, offsets)` with zero offsets. That function moves the triangle's three
    world positions (and the previous frame's, for motion vectors) before the barycentrics and derivatives are
    worked out; normals stay the mesh's, as on ordinary meshes. A new `resolve_triangle_vertices` gives the hooks
    their inputs.
  - The stage gained `meshlet_vertex_output(frag_coord)` (calls `vertex_offset` for the triangle's three vertices)
    and `meshlet_material_fragment` (the standard material's lit look on it, as Bevy's `pbr.wesl` draws meshlets).
  - `prepare_material_meshlet_meshes_main_opaque_pass`: a material whose hooks move vertices gets its own pipeline
    (cached by its hooks shader) with that entry point. A masked material whose hooks cut it out is let through
    (the raster already cut it).
  - `MESHLET_RASTER_IMPORTS`: the first try used paths in the stage, and the material pass failed (`constants` had
    no `MAX_CASCADES_PER_LIGHT`). Bevy gathers a shader's libraries from its import statements only, so the stage
    now comes with imports for main to put at the top.
  - Found and written under *Wiring main needs*: main's vertex stages and a shader's own `fragment` must stay out
    of the meshlet material pass. Without that, the material pass fails on `decompress_vertex`, which was tried.
- **Checks of the new path:**
  - **`moved`:** a lit plane under a point light, tilted up to the right by its vertex offset, compared with the
    same plane tilted on the CPU as an ordinary mesh. They differ by 0.03 per channel (at most 2). The picture was
    looked at: the light's falloff follows the tilt in both.
    - **Proof:** with the offset temporarily left out of the material pass, they differed by 14.04 (exit 1). It
      was put back.
    - The first version tilted the plane above the camera and the ordinary half showed its culled back face, so
      it now tilts sideways.
  - **`mask`:** its material is now `AlphaMode::Mask(0.5)`, as main makes a cut-out shader's. Still 0 pixels on
    the left and 0 holes, so the masked material is shaded (before, the material pass skipped it and nothing would
    have shown).
  - `hooks` and `reach` (vertex offsets on the unlit grid) now go through the hooks material pass and still draw
    whole.
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, moved (0.03), tiling (0.77), colors (0.05), uv1 (0.44),
    unsupported, msaa, device, and draw, grid, hooks, mask, reach, shadow, moved, tiling, colors, uv1 with
    `fallback` (the same numbers), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (11); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31, main's `shaders` test among them)
- **Only the user's machine can show:** `vg-render moved` (and the other hook cases) on the RTX card.

### 2026-12-04 (Guam): job 8, raster hooks, part 2 of 4 🔶
- **Merge:** main's race part 1 (one-way zones) and the finish test project, no conflicts.
- **Part 2 (this run):** the hooks run.
  - **The contract:** the fork exports `MESHLET_RASTER_STAGE` for main to append to a hooks shader. Its vertex
    stage calls `vertex_offset`, and its fragment stage calls `alpha_mask` and then writes the visibility buffer
    (or, in fallback, the 32-bit targets). The helpers it calls live in a new fork library, `raster_hooks.wesl`:
    world position, normal and UV of a cluster vertex, and the writes.
  - **Pipelines:** `prepare_meshlet_raster_hook_pipelines` gives each bin three hardware raster pipelines: main
    view (or the fallback's), shadow view, and directional shadow with unclipped depth. Each is built from the
    hooks shader with the material's bind group at group 1. They are cached per shader, hooks, bin and material
    type.
  - **Drawing:** each bin draws in the same hardware pass as Bevy's pipeline, from the same cluster list, and keeps
    only its own bin's clusters. Bevy's pipeline now skips hook clusters in every view. The raster layouts gained
    the vertex normals and UVs and the instance raster bins.
  - **Not yet:**
    - The material pass still shades from the unmoved surface (part 3).
    - Every bin's pipeline walks all hardware clusters. That costs vertex work per bin, and part 4 compacts the
      clusters by bin.
- **Checks of the new path** (each hooks shader built as main builds one, with the stage appended):
  - `hooks`: the vertex offset is zero. The grid draws with 0 holes through its bin's pipeline.
  - `mask`: the alpha mask cuts away x < 0. 0 pixels are drawn left of the middle, and the right half has 0 holes.
    Only the bin's pipeline can cut, so this also shows Bevy's pipeline skips the bin's clusters.
  - `reach`: the grid stands 2.6 below, out of view, and the vertex offset (2.6, from a `setting_lift()` value in
    the material) lifts it. It draws exactly where `grid` does (same bounding box), with 0 holes.
    - **Proof that the reach matters:** with the declared reach temporarily 0 and the offset unchanged, the grid
      was culled and nothing drew (exit 1). The case was put back.
  - `shadow`: the `mask` grid in front of an ordinary lit wall, with a sun up and to the right. Only the kept half
    casts a shadow: 0 wall pixels in shadow far to the left, 17152 to the right. The picture was looked at: the
    shadow ends at the cut edge.
  - The same four cases pass in fallback, with the same numbers.
- **Checks:**
  - `vg-render`: draw, grid, hooks, mask, reach, shadow, tiling (0.77), colors (0.05), uv1 (0.44), unsupported,
    msaa, device, and draw, grid, hooks, mask, reach, shadow, tiling, colors, uv1 with `fallback` (the same numbers),
    all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (128; main added one)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (128)
  - tessera crate tests ✅ (11); the fork's `raster_hooks` unit test ✅ (1)
  - `tools/run-tests.sh` ✅ (all 31; main added one)
- **Only the user's machine can show:** the hooks on a real card. The RTX card takes the full path; `vg-render mask`,
  `reach` and `shadow` there, and with `fallback`, would show it.

### 2026-12-03 (Guam): job 8, raster hooks, part 1 of 4 🔶
- **Merge:** main's race design, the road test project and the overhaul plan, no conflicts. Main's `CLAUDE.md` now
  has the overhaul rule and `docs/handoff.md`; neither changes Tessera's plan.
- **Planning:** job 8 is split into four parts (see the job). Main's `shaders` feature already defines the hook
  signatures and their reach, so the fork uses those unchanged. The hooks read the material's own settings, so
  the raster passes will need each material's bind group: a bin is one material asset with hooks, not one
  shader file.
- **Part 1 (this run):**
  - **API:** `MeshletRasterHooks` and `Material::meshlet_raster_hooks(&self)`, forwarded by `ExtendedMaterial`,
    in a new file of the fork's own, `meshlet/raster_hooks.rs`. Bevy's `MaterialProperties` lives in
    `bevy_material`, which isn't vendored, so a small extract system per material type copies each material's
    hooks into a render-world map (`MeshletRasterHooksByMaterial`) whenever that type's assets changed.
  - **Bins:** `RasterBins` gives each material with hooks a bin. Bin 0 means no hooks, a bin is freed when its
    material has no instances left, and the lowest free bin is reused. The instance manager keeps each instance's
    `MeshletInstanceRaster { bin, reach }` in a new GPU array (`instance_raster`), kept up to date like the
    material IDs, including when a material's hooks change.
  - **Culling:** all three culling passes bind that array. `aabb_in_frustum` and `should_occlusion_cull_aabb`
    grow the bounds by the reach (in local space, through the instance's smallest scale), so a part that moves
    its vertices isn't culled while they could still show. LOD choice is unchanged.
  - **Routing:** `cull_clusters` sends the clusters of instances with hooks to the hardware rasterizer.
  - The hooks don't run yet (part 2), so a material with hooks draws as it would without them, only always
    through the hardware rasterizer.
- **Checks of the new path:**
  - `vg-render hooks` draws the cracked-grid test (normally all software clusters) with a material that declares
    hooks. It has 0 holes, in full and in fallback.
  - **Proof of the routing:** with the software rasterizer made to write nothing (temporarily), `grid` drew
    nothing ("holes: None", exit 1), while `hooks` still drew the whole grid with 0 holes. Its clusters all went
    to the hardware rasterizer. The shader was put back before the checks.
  - `RasterBins` has a unit test (bins kept, freed and reused). It is the fork's first test of its own. It runs
    from `crates/bevy_pbr` like the tessera crate's, keeping that folder's own `Cargo.lock`:
    `cp ../../editor/Cargo.lock . && CARGO_TARGET_DIR=../../editor/target cargo +1.99.1 test -j2 --features meshlet
    --lib raster_hooks; git checkout Cargo.lock` (✅ 1 passed).
- **Checks:**
  - `vg-render`: draw (drawn), grid (0 holes), hooks (0 holes), tiling (0.77), colors (0.05), uv1 (0.44),
    unsupported, msaa, device, and `draw`, `grid`, `hooks`, `tiling`, `colors`, `uv1` with `fallback` (the same
    numbers), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (127; main added tests)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (127)
  - tessera crate tests ✅ (11)
  - `tools/run-tests.sh` ✅ (all 30; main added one)
- **Not checked yet:** the reach itself (nothing moves until part 2, so nothing on screen depends on it). Part 2's
  test should place a moving part so that only its moved vertices are in view.

### 2026-12-02 (Guam): job 7, the 32-bit fallback, part 4 of 4 ✅ (job 7 done)
- **Merge:** main's vehicle work (drive a vehicle, fittings, exhaust smoke), no conflicts. Nothing Tessera uses
  changed.
- **Part 4 (this run):** in fallback nothing needs `TEXTURE_INT64_ATOMIC`, `SHADER_INT64` or `SUBGROUP`:
  - The main view's pipeline slots hold 32-bit pipelines in fallback, so the render node barely branches. That
    covers its clear, its depth-pyramid downsample, its depth resolve (all with the shadow views' layouts and without
    `MESHLET_VISIBILITY_BUFFER_RASTER_PASS_OUTPUT`) and its hardware raster (`fragment_fallback`).
    `resolve_material_depth` already did this since part 3. Last night's separate fallback resolve pipeline is gone.
  - The software raster pipelines are `Option`s, `None` in fallback, and their dispatch is skipped.
  - The main view's visibility buffer is R32Uint in fallback. It stays only because the raster layout binds it; it
    is no longer cleared each frame.
  - Shaders: `bindings.wesl` binds the 32-bit buffer under `MESHLET_FALLBACK`, and Bevy's 64-bit `fragment` in the
    hardware raster shader is left out under it.
- **The test:** `vg-render ... fallback` now asks wgpu for a device with those three features turned off
  (`disabled_features`, as the `device` case does), so anything in fallback that still used them would fail
  validation.
  - `draw fallback` and `grid fallback` run there and match the full path pixel for pixel; `grid fallback` has 0
    holes.
  - **The test catches a regression:** with the software rasterizer put back in fallback (temporarily), wgpu
    refused its shader on that device. That logs an error but only leaves the meshlet pass undrawn, so `draw` used
    to pass anyway. `draw` now fails when nothing was drawn ("drawn: false"), and `grid` already did ("holes:
    None"). Both exited 1, and the shader was put back before the checks.
- **Checks:**
  - `vg-render`: draw (drawn), grid (0 holes), tiling (0.77), colors (0.05), uv1 (0.44), unsupported, msaa,
    device, and `draw`, `grid`, `tiling`, `colors`, `uv1` with `fallback` (the same numbers), all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (123; main added tests)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (123)
  - tessera crate tests ✅ (11)
  - `tools/run-tests.sh` ✅ (all 29; main added projects)
- **Only the user's machine can show:** a real card without 64-bit atomics. The RTX card has them, so it takes the
  full path. Forcing the fallback there (passing `fallback: true`, or `vg-render ... fallback`) would check it on
  real hardware, and on DirectX 12.

### 2026-12-01 (Guam): job 7, the 32-bit fallback, part 3 of 4 🔶
- **Merge:** nothing new on main.
- **Plan change:** job 7 is now four parts. Last night's plan put two things in part 3: moving the readers onto the
  32-bit targets, and keeping every 64-bit and subgroup pipeline out of fallback. Together that was too much for one
  run, so the second becomes part 4. It also covers the software raster pipelines' `subgroupAny`, which the old plan
  missed.
- **Part 3 (this run):**
  - The fallback raster now also writes the depth's bits to a second R32Uint target (`FallbackTargets {ids,
    depth_bits, depth}`). Where nothing is drawn, the ids are cleared to `u32::MAX`, so cluster 0's triangle 0
    stays drawable.
  - The fallback's main view reads its depth bits the same way a shadow view reads its R32Uint buffer. So it reuses
    Bevy's existing 32-bit pipelines and layouts: the shadow views' depth-pyramid downsample, and their
    resolve-depth layout, through one new pipeline (`meshlet_resolve_depth_fallback_pipeline`) that writes the
    main depth format.
  - The ids feed the material depth (`resolve_material_depth_fallback` in `resolve_render_targets.wesl`) and the
    material shading. `ResourceManager::new` takes `fallback`, and makes those two layouts R32Uint in it. The
    material pipelines get `MESHLET_FALLBACK`, which picks the `r32uint` binding in `bindings.wesl`.
  - The bridge (`fallback_pack.wesl`) is deleted.
- **Checks of the new path:**
  - `draw fallback` and `grid fallback` match the full path pixel for pixel, and `grid fallback` has 0 holes.
  - `colors fallback` (0.05), `uv1 fallback` (0.44) and `tiling fallback` (0.77) match the ordinary renderer exactly
    as well as the full path does.
  - The bridge is gone and the picture is unchanged, so every reader now takes the fallback targets.
- **Checks:**
  - `vg-render`: draw, grid (0 holes), tiling (0.77), colors (0.05), uv1 (0.44), unsupported, msaa, device, and
    `draw`, `grid`, `colors`, `uv1`, `tiling` with `fallback`, all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (114)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (114)
  - tessera crate tests ✅ (11)
  - `tools/run-tests.sh` ✅ (all 26)
- **Only the user's machine can show:** a real card without 64-bit atomics, after part 4.

### 2026-11-30 (Guam): job 7, the 32-bit fallback, part 2 of 3 🔶
The 2026-11-29 run was skipped at the user's request.
- **Merge:** main's vehicle prototype work, no conflicts.
- **Part 2 (this run):** in fallback the main view's hardware raster no longer uses `textureAtomicMax`:
  - `MeshletViewResources.fallback_targets`: an R32Uint id target (`cluster << 7 | triangle`) and a Depth32Float
    depth buffer, made only in fallback and only for the main view (shadow views already rasterize in 32 bits).
  - A fallback hardware raster pipeline (`fragment_fallback` in `visibility_buffer_hardware_raster.wesl`, behind
    `MESHLET_FALLBACK`): it writes the ids as a colour output with depth test Greater (reverse Z); the first raster
    pass clears both targets, the second keeps them, so occlusion culling's two passes add up as before.
  - **A temporary bridge**, `fallback_pack.wesl`: after each hardware raster pass it packs depth and ids into the R64
    visibility buffer, so the resolve and material passes (still 64-bit) draw the picture. It is there only so part
    2 can be checked on its own; part 3 moves those passes onto the fallback targets and deletes it. Until then the
    fallback still needs 64-bit atomics, so main keeps `fallback: false` (see *Wiring main needs*).
  - Shapes decided (code-only): the pipelines live in `MeshletPipelines.fallback` (an `Option`, queued only in
    fallback) with `MeshletPipelines::fallback(world)`; Bevy's own pipelines and their order are unchanged.
- **Checks of the new path:**
  - `draw fallback` and `grid fallback` match the full path's pictures pixel for pixel (max difference 0); `grid
    fallback` has 0 holes.
  - Proof the picture comes from the new targets: with the bridge pass made to write nothing (temporarily), `draw
    fallback` drew no mesh at all (a single flat colour). The shader was put back before the checks.
- **Checks:**
  - `vg-render`: draw, grid (0 holes), tiling (0.77), colors (0.05), uv1 (0.44), unsupported, msaa, device,
    `draw fallback`, `grid fallback` (0 holes) and `tiling fallback` (0.77) all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (114)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (114)
  - tessera crate tests ✅ (11)
  - `tools/run-tests.sh` ✅ (all 26)
- **Only the user's machine can show:** a real card without 64-bit atomics, once part 3 is in.

### 2026-11-29 (Guam): job 7, the 32-bit fallback, part 1 of 3 🔶
The 2026-11-28 nightly run didn't happen; this ran on 2026-11-29 when asked to try again.
- **Merge:** nothing new on main.
- **What the full path needs, mapped:**
  - 64-bit: the software rasterizer (`textureAtomicMax` on R64 plus `subgroupAny`), the main view's hardware raster
    (R64 `depth << 32 | id`), and the clear, resolve and material passes reading R64.
  - Already fine without 64-bit: the culling (instances, BVH, clusters), and shadow views (R32 depth-only with
    32-bit atomics). Push constants (`IMMEDIATES`) are used everywhere.
- **Part 1 (this run):**
  - `MeshletPlugin.fallback` and `MeshletPlugin::fallback_wgpu_features()`: `TEXTURE_ATOMIC`,
    `DEPTH_CLIP_CONTROL`, `IMMEDIATES`, so no `TEXTURE_INT64_ATOMIC`, `SHADER_INT64` or `SUBGROUP`.
  - The device check at `RenderStartup` checks the mode's feature set. `MeshletFallback` is in the render world.
  - In fallback both cluster-culling pipelines get `MESHLET_HARDWARE_RASTER_ONLY`, so `cull_clusters.wesl` sends
    every cluster to the hardware rasterizer. The DAG LOD and the culling are unchanged.
  - `GpuCaps::virtual_geometry_fallback()` (see *Wiring main needs*).
  - `vg-render OUT CASE fallback` runs any case in fallback.
- **Proof the route changes:** fallback's `draw` picture matched the full path's pixel for pixel (both rasterizers
  now use the same exact edge rule since job 3), which could also have meant the flag did nothing. So the software
  rasterizer was made to write nothing, temporarily: the normal `grid` then drew nothing at all (it is all software
  clusters), and `grid fallback` drew it whole with 0 holes. Bevy's shader was put back before anything else.
- **Checks:**
  - `vg-render`: draw, grid (0 holes), tiling (0.77), colors (0.05), uv1 (0.44), unsupported, msaa, device,
    `draw fallback` and `grid fallback` (0 holes) all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (114)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (114)
  - `tools/run-tests.sh` ✅ (all 26)
- **Only the user's machine can show:** a real card without 64-bit atomics (e.g. on DirectX 12), once parts 2 and 3
  are in.

### 2026-11-28 (Guam): job 6, the second UV set ✅ (job 6 done)
- **Merge:** main merged in cleanly.
- **Format:** `MeshletMesh.vertex_uvs_b` holds UV1, uncompressed like UV0, empty when the mesh has none.
  - Bevy's asset version 4 → 5; `tessera::bake::FORMAT_VERSION` 3 → 4.
  - `from_mesh` accepts `UV_1` and/or `COLOR` after `UV_0`. In the packed vertex UV1 comes before the colour, so
    the colour's offset is 32 or 40.
- **GPU:** its own buffer, allocated in step with `vertex_uvs` (8 bytes per vertex both). Meshes without UV1 upload
  their UV0 again, so `uv_b` is `uv` as in the normal renderer. That costs 8 bytes of VRAM per vertex for every
  meshlet mesh, the same trade as the colours.
- **Shaders:**
  - material-shade binding 9 holds UV1; the resolve outputs `uv_b` and its own analytic gradients
    (`ddx_uv_b` / `ddy_uv_b`); both meshlet material pipelines define `VERTEX_UVS_B`
  - `SampleBias` carries both sets' gradients, both multiplied by the UV transform's linear part
  - each of `pbr_fragment.wesl`'s 14 meshlet sample sites now uses the gradients of the set its coordinates come
    from (`@if(STANDARD_MATERIAL_<texture>_UV_B)`), and so does the prepass normal map
- **Bake:** `tessera::bake::prepare` keeps `UV_1` and welds on it. New test `keeps_the_second_uv_set` (with colours
  too, so the moved colour offset is exercised).
- **Screenshot test: `vg-render OUT uv1`.** A plane whose UV1 tiles the checker 4 times (UV0 would show it once),
  with the base-colour texture on `UvChannel::Uv1`, compared with the normal renderer: **0.44** per channel (limit
  2.0); both halves show the 4× tiling. Reading UV0 instead would show a quarter as many cells and fail by far.
  - Not measured separately: using UV1's gradients rather than UV0's. Wrong gradients would pick mips 4× off, the
    error `tiling` measured at 5.51.
- **Checks:**
  - `vg-render`: draw, grid (0 holes), tiling (0.77), colors (0.05), uv1 (0.44), unsupported, msaa and device all
    exit 0
  - `vg-bake`: 1,310,720 triangles in 19.8 s, 20,757,272 bytes (15.8 B per triangle), proxy 78 triangles
  - `tessera` crate tests ✅ (11)
  - feature off: `cargo build` ✅, `cargo test` ✅ (114)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (114)
  - `tools/run-tests.sh` ✅ (all 26)
- **Only the RTX card can show:** the three comparisons on a real driver.

### 2026-11-27 (Guam): job 6, vertex colours 🔶 (the second UV set left)
- **Merge:** main merged in cleanly.
- **Format:** `MeshletMesh.vertex_colors` holds RGBA8 per vertex, the colour sRGB-encoded (8 bits spent where the
  eye sees them; alpha linear), in the same per-meshlet order as the normals and UVs. It is empty when the mesh has
  none, so a mesh without colours costs 89 bytes more on disk, not 4 per vertex.
  - Bevy's asset version 3 → 4; `tessera::bake::FORMAT_VERSION` 2 → 3.
  - `from_mesh` accepts an optional `COLOR` (`Float32x4`) after `UV_0`.
- **GPU:** the mesh manager gives colours their own `PersistentGpuBuffer`, allocated in step with the normals (4
  bytes per vertex both, same order), so the meshlets' `start_vertex_attribute_id` finds them as it finds the UVs.
  Meshes without colours upload white, which costs 4 bytes of VRAM per vertex for every meshlet mesh. That was the
  choice that needs no change to the `Meshlet` struct; a per-meshlet colour offset would avoid it.
- **Shaders:** material-shade binding 8 holds the colours; `get_meshlet_vertex_color` decodes them to linear.
  `visibility_buffer_resolve` interpolates them into `VertexOutput.color`, and both meshlet material pipelines
  define `VERTEX_COLORS`, so `pbr_fragment` applies them as the normal renderer does. White for meshes without
  colours changes nothing.
- **Bake:** `tessera::bake::prepare` keeps `COLOR` and welds on it. New test `keeps_vertex_colours`;
  `fills_in_and_drops_attributes` now drops a tangent instead.
- **Screenshot test: `vg-render OUT colors`.** A plane coloured red to green across and blue down, drawn by the
  meshlet path and the normal renderer side by side like `tiling`: **0.05** per channel (limit 2.0). Without this
  work the meshlet side drew white, far past the limit.
- **Checks:**
  - `vg-render`: draw, grid (0 holes), tiling (0.77), colors (0.05), unsupported, msaa and device all exit 0
  - `vg-bake`: 1,310,720 triangles in 28.4 s, 20,759,322 bytes (15.8 B per triangle), proxy 78 triangles
  - `tessera` crate tests ✅ (10)
  - feature off: `cargo build` ✅, `cargo test` ✅ (102)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (102)
  - `tools/run-tests.sh` ✅ (all 25)
- **Left for the next run:** the second UV set, the same way (in step with the UVs, 8 bytes per vertex; meshes
  without it use the first set), with a `vg-render` case using a material on `UvChannel::Uv1`. The proxy mesh
  doesn't carry colours yet; worth adding when `realtime-gi` needs albedo from it.

### 2026-11-26 (Guam): job 6, texture tiling 🔶 (vertex colours and UV1 left)
- **Merge:** main merged in cleanly.
- **The fix:** the meshlet material pass samples textures with `textureSampleGrad` and the analytic UV gradients
  from `visibility_buffer_resolve.wesl`, but `pbr_fragment.wesl` then transforms the UVs by the material's
  `uv_transform` and left the gradients alone (Bevy's TODO). Both gradients are now multiplied by the transform's
  2×2 linear part (chain rule), in `pbr_fragment.wesl` and in `pbr_prepass.wesl`'s normal-map path. The two
  remaining TODOs of that wording are about parallax mapping's UV shift, outside this job.
- **Screenshot test against the normal renderer: `vg-render OUT tiling`.**
  - The scene: a 2 m plane under a mipmapped 256² checker (white and blue, with its whole mip chain), tiled ×8 with a
    repeating sampler, unlit, seen from 0.5 m up so the distance needs high mips. It is drawn twice, as a meshlet
    mesh (baked with `tessera::bake`) and as an ordinary mesh, each by its own camera into its own 400×600 image.
  - The picture shows the two images side by side. It fails if they differ by more than 2.0 per channel on average
    (`TILING_MAX_DIFF`).
  - Measured: **0.77 with the fix, 5.51 without** (Bevy's shaders put back temporarily). Without the fix the
    meshlet side's distant checker stays sharp and aliased where the normal renderer blurs it.
- **Found on the way:** a camera viewport smaller than its target breaks the meshlet passes (wgpu validation). The
  test first split one window between two cameras; see *Wiring main needs*.
- **Checks:**
  - `vg-render`: draw, grid (0 holes), tiling (0.77), unsupported, msaa and device all exit 0
  - feature off: `cargo build` ✅, `cargo test` ✅ (100)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (100)
  - `tools/run-tests.sh` ✅ (all 25)
- **Left for the next run:** vertex colours and a second UV set in the asset format (bump the version), with a
  test of each.
- **Only the RTX card can show:** the same comparison on a real driver; its texture filtering may differ a little
  from lavapipe's, so the threshold may need a look there.

### 2026-11-24 and 2026-11-25 (Guam): job 4, baking library ✅
The 2026-11-24 run ended before its log entry; its work is described here with tonight's.
- **Merges:** main merged in cleanly both nights.
- **Fork:**
  - `MeshletMesh::write` / `read` write and read the `.meshlet_mesh` format without async. Bevy's saver and loader
    use them too, so there is one format path.
  - `MeshletMesh::from_mesh_with_proxy` also returns the coarsest level: the meshlets no simpler group was made
    from, taken before the BVH reorders them, as one ordinary mesh. `from_mesh` calls it and drops the proxy.
  - **Fixed: bakes differed whenever two ran at once.** METIS keeps its random generator in global state
    (GKlib's `random.c`: `static mt[]`, seeded at the start of each call), so concurrent bakes interleaved its
    draws. Found because the same-bytes test failed whenever `cargo test` ran in parallel and passed on one
    thread. Now one METIS call runs at a time (`metis_lock`). The editor's bake jobs run on threads, so this would
    have hit real use.
- **`tessera::bake`:**
  - `prepare`: triangle lists only; keeps positions, normals and UVs; fills missing normals with angle-weighted
    smooth ones (Bevy's `compute_smooth_normals`) and missing UVs with zeros; drops other attributes; welds
    identical vertices and indexes.
  - `bake` → bytes; `load` → `MeshletMesh`; `proxy_mesh` → the coarse `Mesh`.
  - `KIND` ("meshlet") and `key_parts(source, settings)`: the source bytes, the settings, and the versions
    (Bevy's asset version and `FORMAT_VERSION`). No cache folder or hash of its own: main's `Bakes` keeps them.
  - The bytes: `TSRA`, `FORMAT_VERSION` 2, Bevy's bytes (length first), then the proxy.
- **The crate** now depends on the fork's `bevy_pbr` (`meshlet_processor`), `bevy_tasks` (a bake outside an app
  makes its own task pool) and `bytemuck`. It carries the same `[patch.crates-io]` as the editor, so it builds and
  tests on its own.
- **`vg-bake`** (editor binary, `tessera` feature): bakes the test mesh into a temp folder under its
  `bake::key`, reads it and the proxy back, and prints:
  - 1,310,720 triangles baked in 23.5 s (24.0 s the night before), read back in 17–35 ms
  - 20,759,233 bytes: **15.8 bytes per triangle**, under the 20–30 B estimate in `docs/tessera.md`
  - proxy: 78 triangles
- **Tests** (`crates/tessera`, 9; all pass, repeatedly and in parallel):
  - the same bytes every time, including four bakes on four threads at once
  - a save/load round trip
  - both version numbers checked: a changed `FORMAT_VERSION` or Bevy asset version is rejected, and so are bytes
    cut short
  - missing attributes filled in and extra ones dropped, from an unindexed mesh
  - the key parts change with the settings
  - the proxy has under a tenth of the triangles and the same size
- **Checks:**
  - `vg-render`: the picture looks as before; grid 0 holes
  - feature off: `cargo build` ✅, `cargo test` ✅ (98)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (98)
  - `tools/run-tests.sh` ✅ (all 24)
- **Only the RTX card / the user's machine can show:** bake time on the user's CPU (here 4 cores, debug build with
  dependencies at opt-level 3).

### 2026-11-23 (Guam): job 3, the fill rule ✅ (job 3 done)
- **Merge:** main merged in cleanly.
- **Software rasterizer** (`visibility_buffer_software_raster.wesl`, Bevy's "fixed-point math and top-left rule"
  TODO):
  - Vertices are snapped to 1/256 pixel, measured from the triangle's bounding-box corner, so the edge functions
    are exact `i32`s.
  - A pixel centre exactly on an edge belongs to the triangle only if that edge is a top or left one (worked out from
    the edge function's gradient, so it doesn't depend on winding). Each pixel of an edge shared by two triangles is
    drawn by exactly one of them, and none is missed.
  - Depth is interpolated from the exact weights.
  - The scanline path keeps Bevy's per-row X interval (now from the integer weights, a pixel wider each way); the
    exact per-pixel test decides, so the old "shouldn't be needed, but there's bugs without it" test is now the real
    test.
  - Triangles over 120 pixels across are skipped, because their edge functions would overflow `i32`. Clusters
    reach the software rasterizer only at 64 pixels or less (`cull_clusters.wesl`), so none should reach that.
  - Committed as `a17719a`.
- **New check: `vg-render OUT grid`.**
  - `tessera::test_mesh::jittered_grid(160, 1)` is a square of 51,200 triangles with jittered inner corners (every
    shared edge at an uneven sub-pixel spot) and 0.02 depth bumps (a flat grid simplifies losslessly and would be
    drawn coarse, through the hardware rasterizer).
  - It is drawn unlit; the run fails if any background pixel shows inside the square.
  - Result: 0 holes. Bevy's float rasterizer, put back temporarily, also gave 0 holes here, so on lavapipe the
    check can't tell the two apart. It guards against cracks coming back. The fix shows on cards whose float
    rounding cracks, and in no double writes on shared edges, which a screenshot can't show.
- **Not the fill rule:** `vg-render`'s sphere has 9–13 single dark pixels on the surface in every run, before and
  after the change. They are something else (shadow acne or detail-level seams); worth a look when the shadow or
  LOD work comes.
- **Checks:**
  - `vg-render`: draw, grid, unsupported, msaa and device all exit 0
  - `tessera` crate tests ✅ (3)
  - feature off: `cargo build` ✅, `cargo test` ✅ (81)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (81)
  - `tools/run-tests.sh` ✅ (all 19)
- **Only the RTX card can show:** whether its float rounding cracked before (the grid case there), and the
  rasterizer's speed; integer math may be slightly slower or faster than float.

### 2026-11-22 (Guam): job 3, bug fixes 🔶 (five done, the fill rule left)
- **Merge:** main merged in cleanly; the branch also had an interactive update to this file (main's bake cache,
  the roadmap links).
- **One commit each:**
  1. `e0e84de`: the meshlet prepass and deferred passes bound the material at group 2; their layout is (view, empty,
     meshlet shade, material), so it replaced the shade bind group and left 3 unset. Now 3, like the main pass.
  2. `e3f061a`: the "unclipped" directional-shadow hardware raster pipeline set no primitive state, so it clipped
     depth like the plain one. It now sets `unclipped_depth` (needs `DEPTH_CLIP_CONTROL`, already required). The
     software rasterizer never clipped depth, so the two now agree.
  3. `94842d4`: confirmed by reading `prepare_material_meshlet_meshes_prepass`: `view_key` is made once per view
     and `DEFERRED_PREPASS` was OR-ed into it in the per-material loop, so every later material was treated as
     deferred. Each material now starts from the view's key.
  4. `3cdbffa`: both raster shaders imported `meshlet_cluster_meshlet_ids` / `meshlet_cluster_instance_ids`, which
     `bindings.wesl` doesn't define and nothing uses. Removed.
  5. `9dc0c6e`: a cluster slot costs 32 bytes of VRAM (four queues of a `u32` pair), not 4 as the doc said; the
     2^25 maximum is 1 GiB.
- **Left: the top-left fill rule in fixed point** for the software rasterizer. It is GPU-testable here, but it needs
  its own check: render two triangles sharing an edge and read the visibility buffer back to show no pixel is
  missed or drawn twice. That is the next run's work. `vg-render`'s picture has a few single dark pixels on the
  surface, there on earlier nights too; possibly the float edge test's cracks, which that check should settle.
- **Checks:**
  - `vg-render`: all four cases exit 0 (draw / unsupported / msaa / device); the draw picture looks as before.
  - feature off: `cargo build` ✅, `cargo test` ✅ (79)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (79)
  - `tools/run-tests.sh` ✅ (all 18)
- **Only the RTX card can show:** fixes 1 and 3 matter only with a prepass or deferred camera, which the editor
  doesn't use yet. Fix 2 shows as shadows of things behind the sun's near plane.

### 2026-11-21 (Guam): job 2, no exit on a missing feature ✅
- **Merge:** main merged in; `editor/features.json` conflicted. Took main's version and put back the `tessera`
  note, keeping main's new "Review 2026-11-20" sentence in it.
- **`MeshletPlugin.supported`** (new field): the app's own check, passed in when it adds the plugin (the editor will
  pass `GpuCaps::virtual_geometry()`; the fork can't see the editor). When false, the asset and loader are still
  registered, so meshlet meshes and entities load, but nothing is added on the render side.
- **`MeshletAvailable`** (render-world resource): the device check at `RenderStartup` now sets it instead of
  calling `exit(1)`. Every meshlet render system runs only while it's true (`meshlet_available`), including
  `prepare_material_meshlet_meshes_prepass`, which `prepass/mod.rs` registers and only gated on `InstanceManager`
  (it panicked without `ResourceManager`; the new `device` case found it).
- **MSAA:** a view with MSAA has the meshlet components taken off and is skipped in
  `prepare_meshlet_per_frame_resources`, instead of exiting. The error is logged once per view, and only when there
  are meshlet instances, so cameras that draw no virtual geometry (thumbnails, previews) are left alone. That camera's
  shadow views draw no meshlet meshes either, since the raster pass runs per camera.
- **`cluster_buffer_slots` over 2^25** is clamped with an error instead of exiting.
- **Checks:**
  - `vg-render OUT CASE`, all four exit 0 and save a screenshot:
    - `draw`: mesh drawn (218k pixels differ from the background)
    - `unsupported` (plugin told no): info line, nothing drawn
    - `msaa` (camera `Msaa::Sample4`): error once, nothing drawn
    - `device` (render device made without `TEXTURE_INT64_ATOMIC`): error naming the missing feature, nothing
      drawn
  - feature off: `cargo build` ✅, `cargo test` ✅ (79)
  - `--features tessera`: `cargo build` ✅, `cargo test` ✅ (79)
  - `tools/run-tests.sh` ✅ (all 18)
- **Only the RTX card can show:** nothing new; the real card has the features, so it takes the `draw` path.

### 2026-11-20 (Guam, interactive session): job 5, instances by change ✅
The user asked for this ahead of jobs 2–4: the meshlet systems' CPU cost per frame grew with the number of copies
and, at 100k, took more than a whole 60 fps frame even with nothing moving.
- **Measuring:** the fork records each meshlet system's CPU time in `MeshletCpuTimes` (render world; Beverly's
  performance meter can show it later). `vg-bench COUNT` (editor binary, `tessera` feature) runs headless with COUNT
  copies of a small baked mesh, a camera and a shadowed sun (5 views), and prints ms per frame over 60 frames in three
  phases: static, 1% moving, 1% replaced each frame (despawned and spawned again with another material).
- **`InstanceManager`** keeps instances from frame to frame (packed; a removed one is replaced by the last).
  - Extract reads only changed entities (`Changed` on the mesh, transforms and layers; `Added` and
    `RemovedComponents` for the markers), plus entities waiting for their mesh to load or reload.
  - Material changes come from `RenderMaterialInstances`: `material.rs` now notes each inserted or removed entry
    (`meshlet_changes`, only while the meshlet queue reads them). Material IDs stay stable, and are handed out
    afresh past 60,000 (the material depth target is 16-bit).
  - Uploads write only the changed elements, merged into runs (one full write past a quarter of the elements).
  - Each view's visibility bits are built in full only for a new view or new view layers; otherwise only the
    changed instances are redone.
- **Per view, kept instead of made each frame:**
  - the 16 counter and indirect-argument buffers (reset with a write each frame, so they gained `COPY_DST`)
  - the depth pyramid (remade when the view's size changes; its own texture cache, so its texture is never handed
    to another view)
  - the bind groups (made again only when one of the buffers or texture views they use is a different one)
- **Numbers** (lavapipe, 4 cores, ms of CPU per frame in the four meshlet systems; "frame" is lavapipe drawing and
  doesn't count):

  | copies, phase | before | after |
  |---|---|---|
  | 10k static | 5.82 | 0.77–1.01 |
  | 10k 1% moving | 6.07 | 0.83–1.08 |
  | 100k static | 27.19 | 1.05–1.45 |
  | 100k 1% moving | 27.09 | 1.25–1.59 |
  | 100k 1% replaced | (not measured before) | 3.83 |

  Ranges are two runs on different workers. What's left at 100k: extract 0.3–0.5 ms (the change checks themselves
  look at every entity), resources 0.7–0.9 ms (80 small resets and the texture cache for 5 views), bind groups
  0.015 ms (were 1.2–1.3).
- **Pictures:** `vg-render`'s picture after the change differs from before by about 700 pixels on the edge,
  the same as two runs of the same code differ (the bake or the culling isn't identical run to run; job 4's
  determinism test should look at this).
- **Checks:** feature off: `cargo build` ✅, `cargo test` ✅ (66); `--features tessera`: `cargo test` ✅;
  `tools/run-tests.sh` ✅ (all 17); `vg-render` ✅.
- **Only the RTX card can show:** the same numbers on a real driver, where making buffers and bind groups costs less
  than on lavapipe, so the saving there is mostly the per-copy work.

### 2026-11-20 (Guam): job 1, vendor and build ✅
- **Vendored** `bevy_pbr-0.20.1` from the cargo registry into `crates/bevy_pbr`, untouched (only cargo's `.cargo-ok`
  marker left out), in its own commit, `f12bb5f`. It keeps `LICENSE-MIT` and `LICENSE-APACHE`.
- **Patch and feature:** `editor/Cargo.toml` patches `bevy_pbr` to the vendored path. The `tessera` feature (off by default)
  turns on `bevy/meshlet`, `bevy/meshlet_processor` and the `tessera` crate. METIS builds with the clang and cmake
  already in the container.
- **`crates/tessera`:** `test_mesh::test_mesh(levels, seed)`. It is an icosphere subdivided `levels` times (20 × 4^levels
  triangles, so 8 levels give 1,310,720) with shared edge midpoints, so it is welded and closed. Five octaves of
  seeded value noise (SplitMix64 lattice hash, no `rand`) push it in and out by up to ±15%. It has smooth area-weighted
  normals and zero UVs: exactly POSITION, NORMAL and UV_0, which `MeshletMesh::from_mesh` takes. Two tests: the counts
  are right and the mesh is closed (V − E + F = 2); the same seed gives the same mesh and another seed a different one.
- **`vg-render` (editor binary, `tessera` feature only):**
  1. Probes with `beverly::gpu::render_plugin`, and exits 2 with the missing features if `GpuCaps::virtual_geometry()`
     is false, so the plugin's `exit(1)` is never reached.
  2. Bakes the test mesh in a Startup system (the bake runs on Bevy's task pools, which don't exist before the app).
  3. Draws it with `MeshletPlugin { cluster_buffer_slots: 1 << 16 }`, a `Msaa::Off` camera and a shadowed sun.
  4. Saves `test-output/tessera/test-mesh.png` after 300 frames. At 30 frames the window was still black: the
     pipelines compile in the background, slowly on lavapipe.
- **Numbers (lavapipe, 4 CPU cores):**
  - test mesh 1,310,720 triangles, made in 0.23 s
  - `MeshletMesh::from_mesh` in 34.4–35.0 s (debug profile, dependencies at opt-level 3)
- **Checks:**
  - feature off: `cargo build` ✅ (17 m 55 s from a clean cache), `cargo test` ✅ (66 passed)
  - `--features tessera`: `cargo build` ✅ (9 m 16 s more), `cargo test` ✅ (66 passed)
  - `tessera` crate tests ✅ (2 passed; run in `crates/tessera` with `CARGO_TARGET_DIR=../../editor/target`, since it
    isn't a workspace member)
  - `DISPLAY=:99 BEVERLY_LITE=1 tools/run-tests.sh` ✅, all 17 test projects pass (feature-off player)
  - `vg-render` under Xvfb ✅ (picture checked by eye)
- **Warnings:** the vendored `from_mesh.rs` uses the deprecated `std::f32::MAX` three times (lines 557, 709, 776).
  Left untouched, as upstream has it.
- **Only the RTX card can show:** real frame times, and whether the meshlet path picks the same features through
  wgpu's Vulkan driver there. (gpu-setup says it should.)
