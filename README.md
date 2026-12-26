# Water line backup from a failing orb (2026-12-26)

Not for merging. The orb's system disk went read-only, so this branch keeps
everything of the water thread that had not been pushed.

- `orb/tmp/...`: lab scenes, build, capture and analysis scripts, offline
  simulations, at their original paths. `orb/dev-shm`: the same from /dev/shm.
- `labs-sent/`: the lab archives as they were handed over earlier.
- The parents of this commit are the tips of the unpushed local branches and
  one stash. Restore one with `git branch <name> <commit>` from the table.
  Restore the stash with `git stash store <commit>`.

Most of these branches are drafts of work that landed under another name.

| branch | commit | date | commits not on the remote |
|---|---|---|---|
| b-crest-dropped | b882bcc33a9b270f39841ac8f03d0319461a21b7 | 2026-12-23 | 1 |
| bub-diag | 4fc68cc145e233abf0866193f942f85d0fcee52b | 2026-12-24 | 2 |
| bub-new | a8d94f3ff34f4b3b9952d993f58310e839da1f2b | 2026-12-24 | 5 |
| bub-old | 5d81bfbf905578dae61a8e42f91bcbe42ee169aa | 2026-12-24 | 3 |
| close-diag | f05b8d5405fa888d81351529f14354a4279c7ded | 2026-12-24 | 9 |
| d3-pic | fec9baa4b2a7c3e1f9979d81b67c4fb7ede45fc1 | 2026-12-24 | 1 |
| d3-pic2 | 74cf2b55ca08f39fec9d4435ebcbe539767a4c13 | 2026-12-24 | 1 |
| d3-pic3 | e421f3934bada71c14f930aa28325e731193f649 | 2026-12-24 | 3 |
| depth-diag | 10c9f8f4c1883a405ab1240902fef15b22062e65 | 2026-12-25 | 4 |
| diag-order | 5984a8c709c321f9665e166e2551ba5706bb9855 | 2026-12-24 | 2 |
| dive-oldfog | c71bccc9ff2d006c1aca2b4e361e6156ce4b9351 | 2026-12-24 | 1 |
| film-wip | 127aa94ef1689f3dd9cf309571fc5e69fc60268e | 2026-12-24 | 2 |
| fin | f982422563d1ac512b60ee51aae2782d9a7b6c77 | 2026-12-23 | 3 |
| fin-2 | fa41526f46ca99a6a9777e753998e5ad96e7fcef | 2026-12-23 | 5 |
| flk-x1 | 0cf33c88a2ab1b86edb7d2e4938d0648db6a5f07 | 2026-12-24 | 1 |
| flk-x2 | c0d3979e95634fe69e01e580ed42b4a891ff27b0 | 2026-12-24 | 1 |
| flk-x3 | ef4020895539d26c8ae866cc6f78ae9561a6f0df | 2026-12-24 | 1 |
| flk-x4 | 41ed6ef3f9f94e900e5dcbef2c439c192cca1686 | 2026-12-24 | 1 |
| foam-diag | 0130c7d87f0a9bd3405adb37c62b7c71e50c405a | 2026-12-24 | 14 |
| foam-diag2 | 07f14ddc6f9165142827a87a22b67f4d8e0fc1ef | 2026-12-24 | 3 |
| keep-dive | 8eefee7e7e11c3d3c5d3707acd281ca1732289f6 | 2026-12-24 | 2 |
| lip-before | 2de6e287555dd8ea081908d92ba1f05dc7cbeef7 | 2026-12-23 | 2 |
| shore-diag | facb8436c23be292c5c6aa16cba3bdceb8f4fa28 | 2026-12-24 | 3 |
| side-old | 986e3911e3b586f3209fe97259b1e7963af6f924 | 2026-12-24 | 3 |
| tpad-new | d4dca9c504820fb9ffa4a71cd0d489ecb7544ac2 | 2026-12-24 | 2 |
| tpad-old | d83dca1eab392b5db17f2033b8db9ed0234107a2 | 2026-12-24 | 1 |
| water-awake | 5d6fce69757e3a4d5ccebce7a3003525e06af4df | 2026-12-22 | 1 |
| water-carry | 79de89a6f3bd730d3c823314f47178275de51822 | 2026-12-24 | 3 |
| water-carry-2 | 035312c5583cb3cb6c9496f995e3a3c7ac340afc | 2026-12-24 | 3 |
| water-carry-pre | 79de89a6f3bd730d3c823314f47178275de51822 | 2026-12-24 | 3 |
| water-crests-wip | 7ea36e964bd2923a61c5c11abb2cede0e388356d | 2026-12-26 | 5 |
| water-debris-cost | ce3c9efbaa9299d0a7bb0277097e89058ed72f00 | 2026-12-24 | 2 |
| water-debris-cost-base | 754c2f25542d8baac098e511af43f99d6297dba6 | 2026-12-24 | 3 |
| water-depth-wip | 2295f0480b36dc515d4028012b176afdb3bd3751 | 2026-12-25 | 2 |
| water-dive-wip | 8fd9361712188ad4a086b09a4fe5052391945f0e | 2026-12-24 | 3 |
| water-dry | 93ee386aa2699d628001099a6ee3e11dc498a892 | 2026-12-24 | 4 |
| water-falls | 7721858730a9e585d40564b6c4188f9131b3fcfb | 2026-12-23 | 3 |
| water-falls-2 | fc8af3ada7fbbdae54974e9cffc1fb0041096f27 | 2026-12-23 | 5 |
| water-falls-budget | 4d0b72d64989e655b456901fa9708ed031de260d | 2026-12-23 | 2 |
| water-falls-pre-main | 4ae760492b4af940912571b440bf635589c3208a | 2026-12-23 | 7 |
| water-falls-wip | 9de63fce0e95de939390d616a2c654c558290b7b | 2026-12-23 | 10 |
| water-falls-work | 9de63fce0e95de939390d616a2c654c558290b7b | 2026-12-23 | 10 |
| water-falls-work-old | 2f6042f82273f19eb091944a24af57dd8c727fe7 | 2026-12-23 | 8 |
| water-foam-2 | 2aaee8813a064f05cec14ae1398d85f62a221512 | 2026-12-24 | 1 |
| water-foam-cycle | bdb781102526a5dc6d10beb5acfafcba87c9961c | 2026-12-24 | 2 |
| water-foam-patches | ab846f528e6384988951ec887a7f24bac82a9fbb | 2026-12-24 | 9 |
| water-foam-phase | b24d7918f09a21acddfe6edd82edba77851124bc | 2026-12-24 | 38 |
| water-head | 85a4fe61d2c1cca1c567c7e8da650487d4e01cbd | 2026-12-23 | 2 |
| water-head-2 | 307bb9b40da35c5a2295c019afd69cacdf640843 | 2026-12-23 | 1 |
| water-head-wip | befdfa090601a0fd5eaaae87e56ee6dec78ff442 | 2026-12-23 | 2 |
| water-hits | abd5b109f79bc7b0970af5749f526d0a46a4f03c | 2026-12-24 | 8 |
| water-hits-base | 18a535bd2c3a649039caa26e0d59c05f731a9240 | 2026-12-24 | 9 |
| water-instances | 06c44d4a7d482055e017945f2e3fe10241c62e59 | 2026-12-24 | 47 |
| water-islets | 650a1f5226a376448cdc840fad6428e135a935a3 | 2026-12-24 | 2 |
| water-lip-bed | 0b8d47e33a96dee603497c8c2cc1315bdfea700f | 2026-12-23 | 2 |
| water-lip-wip | 9ea77db226a9c749824eb6717a4ff72f20c569c1 | 2026-12-22 | 3 |
| water-local | 646ac258d875196cc5072696d226d60a115e7e08 | 2026-12-25 | 5 |
| water-local-old | 1fd4e71f1803930d6a89ba66308d2dec92d64f37 | 2026-12-25 | 6 |
| water-long | 204238a87113c7322408c09257be7fd5e083094c | 2026-12-22 | 9 |
| water-long-reach | a202a8dd2d1763942bc1a0dfe38c46091dbecb6c | 2026-12-24 | 15 |
| water-marks | 7f92a7c164bbd220cf37d2610cfb5a76391340f6 | 2026-12-24 | 37 |
| water-next | 0e2bc39beded9080ffae71051e2d2c4cd8481df2 | 2026-12-22 | 11 |
| water-sea-edge | be8b5f8fce67d7e42350971f291023250f8e5ad5 | 2026-12-24 | 1 |
| water-sea-fold | 9c0d60b9447b70beec1f9049eaa59c447148df8e | 2026-12-24 | 8 |
| water-shore-stage | 5d9c1f27726183ff84fa219753defdb70d360b29 | 2026-12-24 | 9 |
| water-shore-stage-2 | eb49560e3c70bc76f6465dec4b85259b1e2eeca4 | 2026-12-24 | 2 |
| water-sparks-2 | f7866da41799a248227c38bf500ce9f23a955e22 | 2026-12-24 | 7 |
| water-sparks-2-pre | f1251d76cebffc62417edc265ff7035e695a636c | 2026-12-24 | 3 |
| water-sparks-base | ef5f45a55ec2fdeafe840822ea3736b4639acc52 | 2026-12-24 | 3 |
| water-sparks-cost | 37114c9c7891a71abcd9fbeb33dea0ab674fc132 | 2026-12-24 | 4 |
| water-sparks-cost-base | 02fb69377bfeeff759089a940386be633ac46d40 | 2026-12-24 | 2 |
| water-sparks-pre | 23d57d8da05dcf3cdbdaf1a979f05a8828780965 | 2026-12-24 | 5 |
| water-stack-pre | f32c6bc4c69548f10973d955c517b0d90bda2b75 | 2026-12-23 | 7 |
| water-star-wip | 5780fee958ee63ccdf7d3c2ad4007ef0282f899a | 2026-12-22 | 2 |
| water-thin | 433a9efcb2501d50c4f06a816c26520d9a8c23c3 | 2026-12-24 | 5 |
| water-thin-old | 13f45c8d02e6be78241db2ae684772efec60e16f | 2026-12-24 | 5 |
| water-thin-pre | 1ab43d747e43a5cd40487548381e3c8484981a97 | 2026-12-24 | 1 |
| water-thin-solids | bad9316bca7dd5bcd92daf2601e1d75db85b9e9a | 2026-12-22 | 1 |
| water-thin-walls | 1ab43d747e43a5cd40487548381e3c8484981a97 | 2026-12-24 | 1 |
| water-trace | 87aa1cbb9344cd39f3c4fb62a116a1802a84fa60 | 2026-12-24 | 9 |
| water-wip | 0e2bc39beded9080ffae71051e2d2c4cd8481df2 | 2026-12-22 | 11 |
| wsl-before-depth | 7bca37e36bc3b52ff0b1769fe014ea742e39263f | 2026-12-24 | 2 |
| wsl-before-rebase | 9713d9df5ee7452b1c893d7a80970d7405e87855 | 2026-12-25 | 3 |
| wsl-wip | ec736539fe36cc0460c9d3239dce87f46e67b018 | 2026-12-24 | 3 |
| stash-water-spray-lip | 7597facc63e65e65a2483ffaea0686dde8cf8c02 | 2026-12-22 | 2 |
