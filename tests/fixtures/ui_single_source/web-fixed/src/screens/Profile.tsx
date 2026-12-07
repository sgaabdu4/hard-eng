import { Modal } from "../ui/Modal";

export function Profile() {
  const wide = window.matchMedia("(min-width: 768px)");
  return (
    <section>
      <a href="#feed">Skip</a>
      <svg>
        <use href="#icon-add" />
        <rect fill="url(#fade)" />
      </svg>
      <img sizes="(min-width: 768px) 50vw, 100vw" />
      <Modal />
      {wide.matches ? "wide" : "narrow"}
    </section>
  );
}
