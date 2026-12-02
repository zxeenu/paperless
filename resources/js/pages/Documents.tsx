import { DocumentListProps } from "@/types/bindings/DocumentListProps";
import laravel from "../../images/laravel.svg";
import DocumentUpload from "@/components/DocumentUpload";

const docs = "https://laravel.com/rust/docs";

export default function Welcome(props: DocumentListProps) {
  return (
    <>
      <div className="relative flex min-h-screen flex-col items-center justify-center overflow-hidden bg-white text-[#706f6c]">
        <DocumentUpload onUploaded={() => {
         alert("Upload completed!")
        }}/>
      </div>
    </>
  );
}
