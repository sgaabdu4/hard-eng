import { useState } from "react";
import { Button } from "./ui/button.tsx";

function App() {
	const [count, setCount] = useState(0);

	return (
		<main>
			<h1>Get started</h1>
			<p>
				Edit <code>src/App.tsx</code> and save to test <code>HMR</code>
			</p>
			<Button
				className="counter"
				onClick={() => setCount((count) => count + 1)}
			>
				Count is {count}
			</Button>
		</main>
	);
}

export default App;
