# Atlas in 3D: every version, kept

King Anjy, 2026-12-24: "All the 3D stuff we have, we're not throwing any version of them away. We're just going to integrate them into
later stuff for different purposes." So nothing here is deleted; each version gets a job. All of it is a mock-up with sample data. Open the
`index.html` files in a browser.

| Version | What it is | What it could be for (a proposal, his to change) |
|---|---|---|
| `../living-map.html` | The first living map, flat: glowing contour lines | The ground everything stands on; a quiet wallpaper |
| `v1-first/` | The first 3D HUD: the Mind with its parts on floating plates | A light version for weaker devices |
| `v2-places/` | A glowing mountain map with nine places: robot bots, a city for Trading, a crystal tower, a globe, the Workshop | The places you fly to: each one the full-screen page of its part of Atlas |
| `brain-and-network/` | Both in one page, with a switch: a living web of neurons that turns into a folded brain and back | The main 3D home: watching Atlas think, live |
| `network-v1/` | The neural network on its own | The main HUD |
| `brain-v1/` | The folded brain on its own, one lobe for each kind of thing | "What does Atlas know?": Memories, Erase and backup pages |

What still has to be solved before any of it goes into Atlas: weight. Version 2 used about 50% of one processor core in the test window,
where an almost empty page used about 30%. The network and the brain need about half of version 2's graphics time (7 to 10 ms a picture on
the laptop's built-in graphics). The other big gap: Atlas doesn't store real links between things yet.
