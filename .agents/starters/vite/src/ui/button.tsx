import type { ReactNode } from "react";

type ButtonProps = {
	children: ReactNode;
	className?: string;
	onClick: () => void;
};

export function Button({ children, className, onClick }: ButtonProps) {
	return (
		<button type="button" className={className} onClick={onClick}>
			{children}
		</button>
	);
}
