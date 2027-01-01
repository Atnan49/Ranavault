import { type ReactNode, useEffect, useRef, useState } from 'react';

interface RevealProps {
    children: ReactNode;
    delayIndex?: number;
    className?: string;
}

export function Reveal({ children, delayIndex = 0, className = '' }: RevealProps) {
    const ref = useRef<HTMLDivElement | null>(null);
    const [visible, setVisible] = useState(false);

    useEffect(() => {
        const el = ref.current;
        if (!el) return;

        if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
            setVisible(true);
            return;
        }

        const observer = new IntersectionObserver(
            ([entry]) => {
                if (entry.isIntersecting) {
                    setVisible(true);
                    observer.disconnect();
                }
            },
            { threshold: 0.12 },
        );

        observer.observe(el);
        return () => observer.disconnect();
    }, []);

    return (
        <div
            ref={ref}
            style={{ transitionDelay: visible ? `${delayIndex * 60}ms` : '0ms' }}
            className={`lp-reveal ${visible ? 'lp-reveal-visible' : ''} ${className}`}
        >
            {children}
        </div>
    );
}
