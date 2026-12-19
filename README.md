# Cafeteria Food Fight

A chaotic 2D top-down multiplayer food fight for 1–4 players. Students battle with hurled pizza, bouncing meatballs, and arcing jello in a school cafeteria — while avoiding the Teacher, Principal, and Lunch Lady who are very much not okay with any of this.

Built with Rust and Bevy 0.15. Native on macOS and Steam Deck. The painted cafeteria keeps its 768×448 world-unit footprint and current camera. Students and tables are 50% larger relative to the room than in the previous compact layout. Four wide tables replace the six smaller ones, and the side pillars are gone so the center and flank lanes stay open. Adults, food, launchers and impacts are more visible; player and projectile hitboxes are unchanged. Table and counter collisions follow their drawn footprints. The HUD stays above the arena.

---

## Gameplay

- **Up to 4 players** join with their gamepads and fight to knock each other out
- **Faster rounds** — 80 starting HP instead of 100 (six pizza hits rather than seven), and picked-up food returns in 3.5 seconds instead of 5. Throw damage, movement, and rematch controls are unchanged.
- **8 food types** — pizza, meatball, jello, grapes, milk carton, spaghetti, banana peel, mystery meat — each with different speed, damage, and trajectory
- **Seven center-case launchers**, including the original Watermelon Catapult and a rare, single-use **Seed Storm**. Pick it up with A / Cross, aim, and tap the right trigger. The striped pink lane and two-note warning thump give everyone three quarters of a second to get behind a table. Five mini melons fan through that lane; one unblocked hit sends a student to detention for the round.
- **One lunch cart per round.** Walk into its handles or sides to shove it into position. It catches the mini melons that strike it from one burst, then tips and disappears. Move behind it; shots that go around the cart are still live.
- **3 projectile trajectories** — straight, arcing (with gravity), and bouncing (wall reflections)
- **NPC authority figures** patrol the cafeteria and chase anyone they catch in the act:
  - **Teacher** — immediately hunts down whoever picks up a launcher, no questions asked
  - **Principal** — wide detection cone, long stun if caught
  - **Lunch Lady** — stationary at the counter but watching
- **Elimination & lunch detention** — when a player's health hits zero they are banished to a corner table for the rest of the round. Each corner has a dedicated detention seat (one per player). Eliminated players can't move, throw, or interact — they just sit there watching.
- **Shake it off** — if an adult catches you, you drop your gear. Hold A / Cross to get moving sooner. You can also wait it out. A short escape window follows, regardless of how you recover. This does not undo elimination.
- Last player standing wins the round
- **Multi-round sessions** — after each round the scoreboard shows cumulative damage dealt and **Detention Slips** (how many rivals you personally sent to lunch detention). Press **START** to play another round with the same players and carry the scores forward, or **B (East)** to return to the main menu and reset everything

Controls are fully gamepad-driven. Plug in Xbox 360 / Xbox One / PS4 / PS5 / Switch Pro controllers and press **A (South)** to join the lobby.

---

## Controls

| Action | Button |
|---|---|
| Move | Left stick |
| Aim | Right stick |
| Pick up food or launcher | A / Cross (South) |
| Recover sooner when caught | Hold A / Cross (South) |
| Pick up melee item | X / Square (West) |
| Melee / defend | RB |
| Throw / Fire | RT |
| Pause / Ready | Start |
| Leave lobby | B / Circle (East) |
| Quit | Select / Back |

---

## Building on macOS

### Prerequisites

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

No Vulkan SDK needed — Bevy uses Metal on macOS.

### Run

```bash
cargo run --release
```

The game opens in a 1280×800 window. Connect Bluetooth controllers via **System Settings → Bluetooth** before launching. The lobby detects them automatically.

For Bluetooth controller pairing troubleshooting, see [MACBOOK.md](MACBOOK.md).

---

## Building for Steam Deck

The Steam Deck runs SteamOS (immutable filesystem). We build inside a persistent Ubuntu 22.04 container via Distrobox so the binary links against glibc 2.35, which is compatible with the host at runtime without needing the container to be active.

### One-time setup on the Deck (Desktop Mode)

`steamdeck.sh` automates the container creation, dependency install, and build. Run it from Konsole on the Deck:

```bash
./steamdeck.sh setup   # one-time: creates Ubuntu 22.04 container, installs Rust + deps
./steamdeck.sh build   # compile release binary
./steamdeck.sh run     # compile and launch directly (Desktop Mode)
```

### Sync source and build

From your development machine, sync the source to the Deck (the script handles the rest):

```bash
rsync -avz --exclude target/ --exclude .git/ --exclude steam_appid.txt \
    ~/path/to/foodwars/ deck@steamdeck:~/foodwars/
```

Then on the Deck:

```bash
./steamdeck.sh build
```

### Add to Steam (Gaming Mode)

1. In Desktop Mode, open Steam → **Add a Game → Add a Non-Steam Game**
2. Browse to `steam-launch.sh` at `/home/deck/foodwars/steam-launch.sh`
3. Switch to Gaming Mode — the game appears in your library

The launch script sets up the environment Gamescope needs to transition from the Steam UI to the game. Do not put `steam_appid.txt` on the Deck — it breaks the Gaming Mode display handoff.

> **Note:** Wired Xbox 360 controllers work out of the box via the `xpad` kernel driver. Plug them into a USB hub connected to the Deck.

For the full deployment guide, see [STEAMDECK.md](STEAMDECK.md).

---

## Tech Stack

- **[Bevy 0.15](https://bevyengine.org/)** — ECS game engine
- **[gilrs](https://gitlab.com/gilrs-project/gilrs)** — gamepad input (default)
- **[steamworks 0.12](https://github.com/nickel-org/steamworks-rs)** — Steam Input backend (optional, `--features steam`)
- Custom AABB collision — no physics engine
- Procedural map — no tilemap crate

---

## Project Status

The core game loop is complete and playable.

- [x] Movement, collision, play area bounds
- [x] All 8 food types with distinct stats
- [x] 7 launcher types with cooldowns and charge-up
- [x] 3 projectile trajectories (straight, arc, bounce)
- [x] NPC state machines (patrol → suspicious → chase → catch)
- [x] Dynamic lobby (1–4 players, press to join)
- [x] Full game flow: menu → lobby → playing → round over
- [x] Elimination & lunch detention (corner tables, last player standing wins)
- [x] Multi-round sessions with cumulative scoring (damage + detention slips)
- [x] Steam Deck Gaming Mode support
- [x] Sprite art for players, NPCs, food, launchers, effects, melee weapons, UI, cafeteria background
- [x] Melee weapon animations: ground sparkle, equipped overlay on player, baguette 3-frame swing, lunch tray parry flash + block pulse
- [x] Audio
- [ ] Additional maps

## Native review gates

On PRs to `main`, **Native Rust quality**, **Per-file native line coverage**, and **Deck playtest package** are required before merge. The quality workflow also runs on `main`. It uses pinned Rust 1.100.1, formatting, locked checks for default and optional Steam Input builds, strict Clippy all/nursery, Rust tests, asset integrity, and checksum-pinned cargo-deny. The release smoke opens the real game executable in an isolated Linux X11 display using Mesa software Vulkan. It verifies native launch, not physical Steam Deck, controller hardware, Steam login, or Gamescope.

The coverage workflow independently builds the current target and the prospective merge with matching tools, measures all tracked Rust files in the default native build, runs Rust tests, and compares each file by its exact covered/executable line ratio. Missing in-scope executable source data blocks the gate; named declarations-only files with no LLVM line data are listed separately, and previously measured files cannot lose their line data. Renamed files retain their previous baseline. The optional Steam-only module (`src/steam.rs`) is outside that executable and is compile/lint checked separately. Recheck both current commits and successful checks before any authorized merge.

On Ubuntu the build requires `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libx11-dev libxi-dev`; the launch smoke additionally uses `mesa-vulkan-drivers xvfb xauth xdotool`. There is no WASM, public release, or deployment in this workflow. The only downloadable output is the temporary PR playtest artifact.

### Steam Deck playtest download

Open the pull request’s **Deck playtest package** Actions job, then its run’s **Artifacts** section. Download **cafeteria-food-fight-steam-deck**, unpack the outer download, and extract the included `food-fight-deck-x86_64.tar.gz` under your Deck home directory. Keep the `assets` directory beside the executable. In Desktop Mode, open Konsole in the extracted `food-fight-deck` folder and run `./run-food-fight.sh`. To play in Gaming Mode, add that script as a Non-Steam Game in Desktop Steam, then switch to Gaming Mode. This launcher is relocatable and doesn’t need Distrobox, Rust, or the older hard-coded `steam-launch.sh` path.

The download uses the default native controller backend. For a Steam shortcut, choose a **Gamepad** layout, not keyboard/mouse emulation. The optional developer Steam Input SDK build is not included. Start opens the lobby, A/South joins, and Start readies up.

The Actions job builds inside a pinned Ubuntu 22.04 container for the same glibc 2.35 compatibility baseline as the existing Distrobox build instructions. It checks ELF x86-64 and symbol requirements and opens the unpacked build through its launcher before making the archive downloadable. That smoke is not a physical Deck playtest. Artifacts are temporary PR downloads, not releases. For graphics or gameplay changes, wait for Bryan to playtest that exact PR build and approve the merge even after CI passes.
