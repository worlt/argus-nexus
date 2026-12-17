/** Build-time switch for client components that need Nexus-specific preview copy. */
export const nexusPreview = process.env.NEXT_PUBLIC_NEXUS_WEBSITE_PREVIEW === "1";
