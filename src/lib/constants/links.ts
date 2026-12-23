/** The developer's Buy Me a Coffee page, shared with Akhil's other apps. */
export const SUPPORT_URL = "https://buymeacoffee.com/builtbyakhil";

/** Akhil's other apps. */
export const MORE_TOOLS_URL = "https://builtbyakhil.com/work";

export const PRIVACY_URL = "https://github.com/akhil272/voxmelody/blob/main/PRIVACY.md";

const CONTACT_EMAIL = "akhilms272@gmail.com";

/** Opens an email about something a model made. The Microsoft Store requires a way to report it. */
export const REPORT_URL = `mailto:${CONTACT_EMAIL}?subject=${encodeURIComponent("VoxMelody: report content")}`;

export const SOCIAL_LINKS = [
  { label: "Instagram", href: "https://www.instagram.com/builtby.akhil", icon: "instagram" },
  { label: "X", href: "https://x.com/builtbyakhil", icon: "x" },
  { label: "LinkedIn", href: "https://www.linkedin.com/in/akhil272/", icon: "linkedin" },
] as const;

export type SocialIcon = (typeof SOCIAL_LINKS)[number]["icon"];

export const ABOUT_PHOTO = "/about/akhil.webp";
