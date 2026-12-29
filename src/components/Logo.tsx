import { BrandMark } from "./BrandMark";

/** Icono de la marca de la barra lateral y del panel de la bandeja (módulo propio: la bandeja no carga la barra lateral). */
export const Logo = () => (
  <span className="logo-icon" aria-hidden>
    <BrandMark />
  </span>
);
