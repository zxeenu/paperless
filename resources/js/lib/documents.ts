import { url } from "@/lib/url";

/** Saves a file the app serves as an attachment, without leaving the page. */
function save(href: string) {
    const link = document.createElement("a");
    link.href = href;
    link.rel = "noopener";
    document.body.append(link);
    link.click();
    link.remove();
}

/** The document's PDF, served by the app, which checks access and logs each request. */
export function documentFileUrl(documentId: string, download = false) {
    return url.GET("/documents/{document}/file", {
        params: { path: { document: documentId }, query: download ? { download } : {} },
    });
}

/** Opens the document's PDF in a new tab. */
export function openDocument(documentId: string) {
    window.open(documentFileUrl(documentId), "_blank", "noopener,noreferrer");
}

/** Saves the document's PDF under its name. */
export function downloadDocument(documentId: string) {
    save(documentFileUrl(documentId, true));
}

/** Saves an approved workflow's signed copy under its name. */
export function downloadSignedDocument(workflowId: string) {
    save(
        url.GET("/workflows/{document_workflow}/signed-document/file", {
            params: { path: { document_workflow: workflowId }, query: { download: true } },
        }),
    );
}

/** Links to the documents page with this hash open its upload drawer. */
export const UPLOAD_HASH = "#upload";

/** How long the documents page shows before a link with `UPLOAD_HASH` opens its drawer. */
export const UPLOAD_OPEN_DELAY_MS = 400;
