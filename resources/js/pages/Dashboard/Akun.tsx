import { Head, router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import DashboardLayout from '../../layouts/DashboardLayout';

interface AkunProps {
    profile: {
        name: string;
        email: string;
        email_verified: boolean;
        has_password: boolean;
    };
}

export default function DashboardAkun({ profile }: AkunProps) {
    const profileForm = useForm({
        name: profile.name,
        email: profile.email,
        current_password: '',
    });

    const passwordForm = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    const submitProfile = (event: FormEvent) => {
        event.preventDefault();
        profileForm.put('/dashboard/akun/profil', {
            preserveScroll: true,
            onSuccess: () => profileForm.reset('current_password'),
        });
    };

    const submitPassword = (event: FormEvent) => {
        event.preventDefault();
        passwordForm.put('/dashboard/akun/sandi', {
            preserveScroll: true,
            onSuccess: () => passwordForm.reset(),
        });
    };

    const revokeOtherSessions = () => {
        router.post('/dashboard/akun/keluar-perangkat-lain', {}, { preserveScroll: true });
    };

    return (
        <>
            <Head title="Akun saya · Ranavault" />
            <DashboardLayout
                title="Akun saya"
                description="Perbarui profil, kata sandi, dan kelola sesi aktif di perangkat lain."
            >
                <div className="space-y-8">
                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Profil & email
                        </h2>
                        <form onSubmit={submitProfile} className="mt-5 max-w-xl space-y-4">
                            <div>
                                <label
                                    htmlFor="akun-name"
                                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Nama lengkap
                                </label>
                                <input
                                    id="akun-name"
                                    type="text"
                                    required
                                    value={profileForm.data.name}
                                    onChange={(e) => profileForm.setData('name', e.target.value)}
                                    className="rv-input"
                                />
                                {profileForm.errors.name ? (
                                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                        {profileForm.errors.name}
                                    </p>
                                ) : null}
                            </div>

                            <div>
                                <label
                                    htmlFor="akun-email"
                                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Email
                                </label>
                                <input
                                    id="akun-email"
                                    type="email"
                                    autoComplete="email"
                                    required
                                    value={profileForm.data.email}
                                    onChange={(e) => profileForm.setData('email', e.target.value)}
                                    className="rv-input"
                                />
                                {profileForm.errors.email ? (
                                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                        {profileForm.errors.email}
                                    </p>
                                ) : null}
                            </div>

                            {profile.has_password ? (
                                <div>
                                    <label
                                        htmlFor="akun-profile-pw"
                                        className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                    >
                                        Kata sandi saat ini (diperlukan bila mengganti email)
                                    </label>
                                    <input
                                        id="akun-profile-pw"
                                        type="password"
                                        autoComplete="current-password"
                                        value={profileForm.data.current_password}
                                        onChange={(e) =>
                                            profileForm.setData('current_password', e.target.value)
                                        }
                                        className="rv-input"
                                    />
                                    {profileForm.errors.current_password ? (
                                        <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                            {profileForm.errors.current_password}
                                        </p>
                                    ) : null}
                                </div>
                            ) : null}

                            <button
                                type="submit"
                                disabled={profileForm.processing}
                                className="rv-btn-primary"
                            >
                                {profileForm.processing ? 'Menyimpan...' : 'Simpan profil'}
                            </button>
                        </form>
                    </section>

                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            {profile.has_password ? 'Ubah kata sandi' : 'Atur kata sandi'}
                        </h2>
                        <form onSubmit={submitPassword} className="mt-5 max-w-xl space-y-4">
                            {profile.has_password ? (
                                <div>
                                    <label
                                        htmlFor="pw-current"
                                        className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                    >
                                        Kata sandi saat ini
                                    </label>
                                    <input
                                        id="pw-current"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                        value={passwordForm.data.current_password}
                                        onChange={(e) =>
                                            passwordForm.setData('current_password', e.target.value)
                                        }
                                        className="rv-input"
                                    />
                                    {passwordForm.errors.current_password ? (
                                        <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                            {passwordForm.errors.current_password}
                                        </p>
                                    ) : null}
                                </div>
                            ) : null}

                            <div>
                                <label
                                    htmlFor="pw-new"
                                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Kata sandi baru
                                </label>
                                <input
                                    id="pw-new"
                                    type="password"
                                    autoComplete="new-password"
                                    required
                                    minLength={8}
                                    value={passwordForm.data.password}
                                    onChange={(e) =>
                                        passwordForm.setData('password', e.target.value)
                                    }
                                    className="rv-input"
                                />
                                {passwordForm.errors.password ? (
                                    <p className="mt-1.5 text-[13px] text-[var(--danger)]">
                                        {passwordForm.errors.password}
                                    </p>
                                ) : null}
                            </div>

                            <div>
                                <label
                                    htmlFor="pw-confirm"
                                    className="mb-1.5 block text-[14px] font-medium text-[var(--ink)]"
                                >
                                    Ulangi kata sandi baru
                                </label>
                                <input
                                    id="pw-confirm"
                                    type="password"
                                    autoComplete="new-password"
                                    required
                                    minLength={8}
                                    value={passwordForm.data.password_confirmation}
                                    onChange={(e) =>
                                        passwordForm.setData(
                                            'password_confirmation',
                                            e.target.value,
                                        )
                                    }
                                    className="rv-input"
                                />
                            </div>

                            <button
                                type="submit"
                                disabled={passwordForm.processing}
                                className="rv-btn-primary"
                            >
                                {passwordForm.processing ? 'Menyimpan...' : 'Simpan kata sandi'}
                            </button>
                        </form>
                    </section>

                    <section className="rv-card p-6 sm:p-8">
                        <h2 className="text-[18px] font-semibold text-[var(--ink)]">
                            Sesi perangkat lain
                        </h2>
                        <p className="mt-2 max-w-[60ch] text-[15px] leading-relaxed text-[var(--ink-muted)]">
                            Keluarkan akun Anda dari seluruh browser atau HP lain yang masih masuk.
                            Sesi pada perangkat ini tetap aktif.
                        </p>
                        <div className="mt-5">
                            <button
                                type="button"
                                onClick={revokeOtherSessions}
                                className="rv-btn-danger"
                            >
                                Keluar dari perangkat lain
                            </button>
                        </div>
                    </section>
                </div>
            </DashboardLayout>
        </>
    );
}
