import { Link } from '@inertiajs/react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <div className="flex min-h-dvh items-center justify-center bg-[#090A0C] px-6 text-[#FEFFFF]">
            <main className="w-full max-w-[460px] rounded-[16px] border border-[#1E2024] bg-[#131417] p-7">
                <div className="flex items-center gap-4">
                    <span className="border-r border-[#262830] pr-4 font-[family-name:var(--font-mono)] text-[24px] font-semibold text-[#DAC6F9]">
                        {error.status}
                    </span>
                    <p className="text-[14px] leading-relaxed text-[#AFB0B2]">{error.message}</p>
                </div>
                <div className="mt-6">
                    <Link href="/" className="rv-btn-secondary text-[13px]">
                        Kembali ke Beranda
                    </Link>
                </div>
            </main>
        </div>
    );
}
