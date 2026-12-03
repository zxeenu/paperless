// This file is generated. Do not edit manually.

export interface ValidationErrors {
message: string;
errors: Record<string, string[]>;
}

type DashboardPageProps = { laravel_version: string, welcome_text: string, title: string, };

type DocumentListProps = { laravel_version: string, welcome_text: string, title: string, documents: Array<DocumentListItem>, current_page: bigint, last_page: bigint, per_page: bigint, total: bigint, };

type DownloadLinkResponse = { url: string, };

type UploadLinkResponse = { key: string, url: string, method: string, headers: { [key in string]: string }, expires_in: bigint, };

export interface RouteContracts {
    "GET./": {
validation: ValidationErrors;
response: DashboardPageProps;
};
    "GET./documents": {
validation: ValidationErrors;
response: DocumentListProps;
};
    "GET./documents/{document}/download-link": {
validation: ValidationErrors;
response: DownloadLinkResponse;
};
    "POST./documents/upload/start": {
validation: ValidationErrors;
response: UploadLinkResponse;
};
    "POST./webhooks/rustfs": {
validation: ValidationErrors;
response: void;
};
}
