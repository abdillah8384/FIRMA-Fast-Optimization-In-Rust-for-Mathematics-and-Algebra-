/** @type {import('tailwindcss').Config} */
// FIRMA Studio palette: soft warm greys (easy on the eyes) with one calm blue-teal accent.
// The neutral scale replaces Tailwind's slate (and white), so every surface is lightly tinted;
// the accent is used for the primary action, selection and focus only. No gradients, no glow.
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        white: "#f5f3ee", // panel / editor surface: soft warm grey, never pure white
        slate: {
          50: "#f0eee9",
          100: "#eceae4", // app background
          200: "#dedad2", // hairlines
          300: "#c9c4ba",
          400: "#9a948a",
          500: "#69645b", // secondary text (5.3:1 on the panels)
          600: "#524e47",
          700: "#3e3b36",
          800: "#33312d",
          850: "#2a2925",
          900: "#2b2a27", // ink
          950: "#1f1e1b",
        },
        brand: {
          50: "#ebf3f6",
          100: "#d4e6ec",
          200: "#acd0dc",
          300: "#80b5c8",
          400: "#5598b0",
          500: "#3a7f99",
          600: "#2b6c8a", // accent: calm blue-teal
          700: "#245a73",
          800: "#1f4a5e",
          900: "#1b3e4f",
          950: "#122a37",
        },
      },
      fontFamily: {
        sans: ["'Inter'", "'Segoe UI'", "system-ui", "sans-serif"],
        mono: ["'JetBrains Mono'", "'Cascadia Code'", "'Consolas'", "monospace"],
      },
      boxShadow: {
        card: "0 1px 2px rgba(43, 42, 39, 0.04), 0 2px 8px -2px rgba(43, 42, 39, 0.06)",
        glow: "0 1px 2px rgba(43, 42, 39, 0.08)",
      },
      zIndex: { menu: "40", modal: "50", toast: "60" },
    },
  },
  plugins: [],
};
