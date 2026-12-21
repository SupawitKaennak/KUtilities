import colors from "tailwindcss/colors";

const neutralPalettes = Object.fromEntries(
  ["slate", "gray", "zinc", "stone", "indigo", "violet", "purple"].map(name => [name, colors.neutral])
);
/** @type {import('tailwindcss').Config} */
export default { content: ["./index.html", "./src/**/*.{ts,tsx}"], theme: { extend: { colors: neutralPalettes } }, plugins: [] };
