import laravel from '../../images/laravel.svg';
import type { components } from '@/types/api';

const docs = 'https://laravel.com/rust/docs';

type PageProps = components['schemas']['DashboardPageProps'];

export default function Welcome(props: PageProps) {
    return (
        <>
            <div className="relative flex min-h-screen flex-col items-center justify-center overflow-hidden bg-white text-[#706f6c]">
                <footer className="absolute inset-x-0 bottom-6 flex items-center justify-center gap-4">
                    <img
                        src={laravel}
                        alt="Laravel"
                        title={`Laravel for Rust v${props.laravel_version}`}
                        className="h-6 w-auto opacity-65"
                    />
                    <a
                        href={docs}
                        target="_blank"
                        className="font-medium text-zinc-450 underline decoration-zinc-500/30 underline-offset-4 transition hover:decoration-zinc-500 text-[11px]"
                    >
                        Documentation v{props.laravel_version}
                    </a>
                    {props.welcome_text}
                </footer>
            </div>
        </>
    );
}
