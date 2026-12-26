# Learn by playing

On a fresh profile, open Ododo at the root. On the web, finish the account screen first or choose offline play on a standalone build. **Learn the basics** starts with one tile. **Choose a mode tutorial** opens Puzzles, Head-to-Head and Tactics. **Skip tutorial** leaves both games available on the first visit to their menus.

## Try it

1. Count Harteld’s bottom marks. Try **1**, ask for a hint, then pick **2**. Use **Try again** to reset just this question.
2. Find the ivory back. Both tiles show Harteld, but only the right one is yours.
3. Choose **B** and tap gold to match the green ring. Watch the link thicken.
4. Place **B** between the green and orange neighbors to match both colors.
5. Place **C**, the blue zigzag, on gold. Check the two pressure counts before continuing to the removal.
6. Select Harteld and take the upper branch to the flag. The other two-step route is legal too.
7. Try **B** without support, then move **A** to gold. Its green neighbor helps it leave.
8. Move **B** to gold. Its teal match ties the blue hit, so the neighbor still helps.
9. Pick **A**. Its three rings need two different helpers. **B** shares two colors with a single helper.
10. Move **A** two steps through the middle to the flag. **B** matches a rival, so it has no helper.
11. Select ivory, then the adjacent charcoal tile. Both keep their owners.
12. Hop Harteld two steps to the middle flag. Try moving Harteld again, then bring the green helper one step along the lower path. When the green link returns, hop Harteld two more steps to the right flag.
13. Choose **Puzzles**. Place Squib at the root, then walk to the green leaf. Open Puzzles to start with First Bloom.
14. Open **Head-to-Head**. Place Squib on the outlined home site just below the center. In the midgame position swap that ivory tile with the charcoal center. Check the broken Fan and then the new one. Play the rival’s reply to see which four sites survived. Open the lobby to review the saved deck.

Tap or click the board, or move focus with Tab, Shift+Tab or the arrow keys and confirm with Enter or Space.

## Resume or replay

Choose **Exit lesson**, then open **Tutorials** at the top of any menu. **Resume** opens the first unsolved step with a fresh board. You can close and reopen the game between steps. **Skip** dismisses the current offer and keeps any steps you’ve solved.

**Replay** starts at the first step and keeps your furthest checkpoint. If you’ve already finished a course, you can pause and resume a replay without losing your completion. Progress is local to this device. If browser storage is blocked, it lasts for the current session only.

## Reset only these lessons

On the browser origin you are testing, run the following in the console and visit the root again.

```js
localStorage.removeItem("ododo.tutorial.v1")
location.assign("/")
```

On desktop, close the game and move the file `$XDG_DATA_HOME/apa-kan/ododo.tutorial.v1` aside. The default data directory is `~/.local/share`. Keep the rest of the profile intact, including account keys and saved decks.

## Verification

Run `cargo test --locked -p apa-kan --no-default-features --lib tutorial` for the exercises and `cargo test --locked -p apa-kan --lib shell` for shell state. The web CI job runs the compiled game with a disposable host. To reproduce locally use `SMOKE_TUTORIAL=all cargo run --release --locked -p apa-kan-smoke -- --build --hosted --out smoke-out`. Open `smoke-out/tutorial.html` alongside its PNG files for the full gallery. See [web testing](../../packaging/web/README.md) for individual profiles.

The browser driver uses pointer, keyboard and touch input on the canvas. It checks that no gameplay requests or sockets start during practice. The web account screen runs separately before the game. These automated runs do not measure how quickly new players learn.

## Captures from the game

The reference prototype and illustrated script guided the tile callouts, ownership key, tree and Fan markers. The game uses Ododo branding, the Tutorials menu and the existing tile inspector. The prototype’s scene shortcuts stay out of the game.

![Desktop and phone views of Harteld, capture pressure, mode choice, the two-leaf solution, the rival Fan and the surviving ivory Fan](frames/tutorial-contact.png)

| Exercise | Desktop | Portrait phone |
| --- | --- | --- |
| Count the dots below Harteld | [Anatomy](frames/tutorial-desktop-01-anatomy.png) | [Anatomy](frames/tutorial-phone-01-anatomy.png) |
| See one hit on each tile before the rival falls | [Pressure](frames/tutorial-desktop-09-pressure.png) | [Pressure](frames/tutorial-phone-09-pressure.png) |
| Fill both leaves at par | [Crown Ascent](frames/tutorial-desktop-20-leaves.png) | [Crown Ascent](frames/tutorial-phone-20-leaves.png) |
| Find the rival’s four linked sites | [Rival Fan](frames/tutorial-desktop-23-rival-fan.png) | [Rival Fan](frames/tutorial-phone-23-rival-fan.png) |
| Compare the four sites after the swap | [Your Fan](frames/tutorial-desktop-25-ivory-fan.png) | [Your Fan](frames/tutorial-phone-25-ivory-fan.png) |
| Verify that the same sites survived the reply | [Hold](frames/tutorial-desktop-27-hold.png) | [Hold](frames/tutorial-phone-27-hold.png) |

The Web WASM workflow publishes the larger gallery, including the Fan reversal, narrow layout and phone rotation, in the web-smoke artifact.
