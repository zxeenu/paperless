import { api } from "@/lib/api";

/** Opens the document's PDF in a new tab, through a short-lived download link. */
export async function openDocument(documentId: string) {
    const { data, error } = await api.GET("/documents/{document}/download-link", {
        params: { path: { document: documentId } },
    });

    if (error || !data) {
        throw new Error("The download link could not be generated.");
    }

    window.open(data.url, "_blank", "noopener,noreferrer");
}
