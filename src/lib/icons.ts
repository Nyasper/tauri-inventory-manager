import type { Component } from "svelte";
import type { LucideProps } from "@lucide/svelte";
import {
  Apple,
  Archive,
  Bath,
  BatteryCharging,
  Beer,
  Book,
  Box,
  Boxes,
  BriefcaseBusiness,
  Broom,
  BroomSparkles,
  Brush,
  Candy,
  ChefHat,
  Coffee,
  Container,
  Cookie,
  CupSoda,
  Droplets,
  Egg,
  Gift,
  GlassWater,
  Headphones,
  HeartPulse,
  IceCreamBowl,
  Laptop,
  Lightbulb,
  Lollipop,
  Milk,
  MopSparkles,
  Package,
  PackageOpen,
  PaintBucket,
  Pill,
  Printer,
  Salad,
  Scissors,
  Shirt,
  ShoppingBasket,
  ShoppingCart,
  ShowerHead,
  Smartphone,
  SoapDispenserDroplet,
  SprayCan,
  Store,
  Syringe,
  Tag,
  Toilet,
  Utensils,
  Warehouse,
  WashingMachine,
  Wine,
  Wrench,
} from "@lucide/svelte";

export type IconName =
  | "box"
  | "boxes"
  | "package"
  | "package-open"
  | "archive"
  | "container"
  | "warehouse"
  | "store"
  | "cup-soda"
  | "glass-water"
  | "coffee"
  | "milk"
  | "wine"
  | "beer"
  | "apple"
  | "egg"
  | "cookie"
  | "candy"
  | "lollipop"
  | "salad"
  | "utensils"
  | "chef-hat"
  | "ice-cream-bowl"
  | "spray-can"
  | "broom"
  | "broom-sparkles"
  | "mop-sparkles"
  | "soap-dispenser-droplet"
  | "toilet"
  | "brush"
  | "paint-bucket"
  | "droplets"
  | "bath"
  | "shower-head"
  | "washing-machine"
  | "shirt"
  | "gift"
  | "pill"
  | "syringe"
  | "scissors"
  | "shopping-basket"
  | "shopping-cart"
  | "briefcase-business"
  | "lightbulb"
  | "battery-charging"
  | "laptop"
  | "smartphone"
  | "headphones"
  | "printer"
  | "book"
  | "wrench"
  | "heart-pulse"
  | "tag";

type LucideIcon = Component<LucideProps>;

export const ICONS: Record<IconName, LucideIcon> = {
  box: Box,
  boxes: Boxes,
  package: Package,
  "package-open": PackageOpen,
  archive: Archive,
  container: Container,
  warehouse: Warehouse,
  store: Store,
  "cup-soda": CupSoda,
  "glass-water": GlassWater,
  coffee: Coffee,
  milk: Milk,
  wine: Wine,
  beer: Beer,
  apple: Apple,
  egg: Egg,
  cookie: Cookie,
  candy: Candy,
  lollipop: Lollipop,
  salad: Salad,
  utensils: Utensils,
  "chef-hat": ChefHat,
  "ice-cream-bowl": IceCreamBowl,
  "spray-can": SprayCan,
  broom: Broom,
  "broom-sparkles": BroomSparkles,
  "mop-sparkles": MopSparkles,
  "soap-dispenser-droplet": SoapDispenserDroplet,
  toilet: Toilet,
  brush: Brush,
  "paint-bucket": PaintBucket,
  droplets: Droplets,
  bath: Bath,
  "shower-head": ShowerHead,
  "washing-machine": WashingMachine,
  shirt: Shirt,
  gift: Gift,
  pill: Pill,
  syringe: Syringe,
  scissors: Scissors,
  "shopping-basket": ShoppingBasket,
  "shopping-cart": ShoppingCart,
  "briefcase-business": BriefcaseBusiness,
  lightbulb: Lightbulb,
  "battery-charging": BatteryCharging,
  laptop: Laptop,
  smartphone: Smartphone,
  headphones: Headphones,
  printer: Printer,
  book: Book,
  wrench: Wrench,
  "heart-pulse": HeartPulse,
  tag: Tag,
};

export interface IconOption {
  value: IconName;
  label: string;
  group: string;
}

export const ICON_OPTIONS: IconOption[] = [
  { value: "cup-soda", label: "Vaso refresco", group: "Bebidas" },
  { value: "glass-water", label: "Vaso agua", group: "Bebidas" },
  { value: "coffee", label: "Café", group: "Bebidas" },
  { value: "milk", label: "Leche", group: "Bebidas" },
  { value: "wine", label: "Vino", group: "Bebidas" },
  { value: "beer", label: "Cerveza", group: "Bebidas" },
  { value: "apple", label: "Fruta", group: "Alimentos" },
  { value: "egg", label: "Huevos", group: "Alimentos" },
  { value: "cookie", label: "Galletas", group: "Alimentos" },
  { value: "candy", label: "Dulces", group: "Alimentos" },
  { value: "lollipop", label: "Caramelo", group: "Alimentos" },
  { value: "salad", label: "Ensalada", group: "Alimentos" },
  { value: "utensils", label: "Cubiertos", group: "Alimentos" },
  { value: "chef-hat", label: "Cocina", group: "Alimentos" },
  { value: "ice-cream-bowl", label: "Helado", group: "Alimentos" },
  { value: "spray-can", label: "Aerosol", group: "Limpieza" },
  { value: "broom", label: "Escoba", group: "Limpieza" },
  { value: "broom-sparkles", label: "Barrido", group: "Limpieza" },
  { value: "mop-sparkles", label: "Mopa", group: "Limpieza" },
  {
    value: "soap-dispenser-droplet",
    label: "Dispensador de jabón",
    group: "Limpieza",
  },
  { value: "toilet", label: "Inodoro", group: "Limpieza" },
  { value: "brush", label: "Cepillo", group: "Limpieza" },
  { value: "paint-bucket", label: "Balde", group: "Limpieza" },
  { value: "droplets", label: "Gotas", group: "Limpieza" },
  { value: "bath", label: "Baño", group: "Higiene" },
  { value: "shower-head", label: "Ducha", group: "Higiene" },
  { value: "washing-machine", label: "Lavadora", group: "Higiene" },
  { value: "shirt", label: "Ropa", group: "Higiene" },
  { value: "gift", label: "Regalo", group: "Varios" },
  { value: "pill", label: "Pastillas", group: "Varios" },
  { value: "syringe", label: "Inyección", group: "Varios" },
  { value: "scissors", label: "Tijeras", group: "Varios" },
  { value: "box", label: "Caja", group: "Contenedores" },
  { value: "boxes", label: "Cajas", group: "Contenedores" },
  { value: "package", label: "Paquete", group: "Contenedores" },
  { value: "package-open", label: "Paquete abierto", group: "Contenedores" },
  { value: "archive", label: "Archivo", group: "Contenedores" },
  { value: "container", label: "Contenedor", group: "Contenedores" },
  { value: "warehouse", label: "Almacén", group: "Contenedores" },
  { value: "store", label: "Tienda", group: "Contenedores" },
  { value: "shopping-cart", label: "Carrito", group: "Varios" },
  { value: "shopping-basket", label: "Canasta", group: "Varios" },
  { value: "briefcase-business", label: "Oficina", group: "Varios" },
  { value: "lightbulb", label: "Bombilla", group: "Varios" },
  { value: "battery-charging", label: "Batería", group: "Varios" },
  { value: "printer", label: "Impresora", group: "Varios" },
  { value: "laptop", label: "Portátil", group: "Varios" },
  { value: "headphones", label: "Audífonos", group: "Varios" },
  { value: "smartphone", label: "Teléfono", group: "Varios" },
  { value: "book", label: "Libro", group: "Varios" },
  { value: "wrench", label: "Llave inglesa", group: "Varios" },
  { value: "heart-pulse", label: "Salud", group: "Varios" },
  { value: "tag", label: "Etiqueta", group: "Varios" },
];

const CATEGORY_ICON_FALLBACKS: Record<string, IconName> = {
  bebidas: "cup-soda",
  alimentos: "apple",
  limpieza: "spray-can",
  higiene: "droplets",
  otros: "boxes",
};

export function iconNameFor(value: string | null | undefined): IconName {
  if (!value) return "box";
  const key = value.toLowerCase();
  if (Object.hasOwn(ICONS, key)) return key as IconName;
  for (const [label, icon] of Object.entries(CATEGORY_ICON_FALLBACKS)) {
    if (key.includes(label)) return icon;
  }
  return "box";
}
