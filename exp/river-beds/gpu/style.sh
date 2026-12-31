[ -n "$STYLE" ] || exit 0
printf 'import { file } from "@origingame/engine/author";\nexport default file.look({ extends: ["storybook"], %s });\n' "$STYLE" > $1/content/looks/style.ts
