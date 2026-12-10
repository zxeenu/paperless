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

/** Opens an approved workflow's signed copy in a new tab, through a short-lived download link. */
export async function openSignedDocument(workflowId: string) {
    const { data, error } = await api.GET(
        "/workflows/{document_workflow}/signed-document/download-link",
        { params: { path: { document_workflow: workflowId } } },
    );

    if (error || !data) {
        throw new Error("The download link could not be generated.");
    }

    window.open(data.url, "_blank", "noopener,noreferrer");
}

/** Links to the documents page with this hash open its upload drawer. */
export const UPLOAD_HASH = "#upload";

/** How long the documents page shows before a link with `UPLOAD_HASH` opens its drawer. */
export const UPLOAD_OPEN_DELAY_MS = 400;
