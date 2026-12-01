# Shared design language

Styles the engine's default UI pack and origin-agent surfaces (not the
platform portal). [`tokens/`](tokens/) holds the values; consumers use its
named roles, never a second palette or scale. [UI](../../docs/ui.md) owns
composition and accessibility.

- Content leads; floating chrome may use glass, content surfaces stay flat.
- Neutral surfaces leave hue for meaning and game roles.
- Every ground has its ink, with contrast in both schemes and over the scene.
- Type, spacing and shape use the theme's steps.
- Icon-only actions carry an accessible label.
- State is never hue alone; empty, pending and failed stay distinguishable.
- Motion gives feedback, is interruptible and respects reduced motion.
- Phone layouts keep controls reachable; density is a theme choice.
