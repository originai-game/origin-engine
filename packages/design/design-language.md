# Shared design language

This language styles the engine's default UI pack and origin-agent surfaces.
A game can use another pack or its own art. The platform portal has its own
design system; this package does not specify that product.

## Values and carriers

[`tokens/`](tokens/) owns palette seeds, scheme colours, type, spacing, density,
shape, effects, motion, states and game roles. The generated `tokens.json`
exports one tree. `og-ui-next` generates the default pack from the same CSS
tokens; [README](README.md) owns regeneration commands.
Consumers select named roles, not a second palette or scale.

## Use

- Content leads. Floating chrome can use glass; content surfaces remain flat.
- Neutral surfaces and primary controls leave hue for meaning and game roles.
- Pair every ground with its intended ink. Text needs contrast over the scene,
  including both schemes and translucent surfaces.
- Type uses the theme ramp and font roles; spacing and shape use theme steps.
- Icons carry one meaning, with an accessible label for icon-only actions.
- State is not hue alone: use text, shape or a distinct indicator as well.
- Real data, unavailable, empty, pending and failed states remain distinguishable.
- Motion gives feedback, is interruptible and respects reduced-motion settings.
- Phone layouts keep controls reachable and content readable; density is a
  theme choice, not a separate hand-maintained token system.

Built-in game UI uses Tailwind utility classes and pack slots over these roles.
The composition and accessibility contract belongs to [UI](../../docs/ui.md),
not a parallel web component catalogue. Tests under [`tests/`](tests/) check
contrast and token relationships; rendered states still require review.
