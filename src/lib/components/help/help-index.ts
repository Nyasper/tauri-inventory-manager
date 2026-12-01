import { normalizeSearch } from "#lib/utils/search.js";

export type HelpSectionId =
  "general" | "dashboard" | "products" | "movements" | "suppliers" | "settings" | "faq";

export interface HelpEntry {
  section: HelpSectionId;
  heading: string;
  content: string;
  faqIndex?: number;
}

export const HELP_ENTRIES: HelpEntry[] = [
  {
    section: "general",
    heading: "Introducción y Almacenamiento Local",
    content:
      "Gestor de Inventario es una aplicación de escritorio con control de existencias, presentaciones fraccionadas, trazabilidad histórica de movimientos y gestión de proveedores. Toda la información se almacena localmente en inventory.db con SQLite sin depender de internet ni servidores externos.",
  },
  {
    section: "general",
    heading: "Estructura de la Interfaz",
    content:
      "Barra lateral Sidebar para saltar entre Dashboard, Productos, Movimientos, Proveedores, Ajustes y Ayuda. Cabecera Header con conmutador de Modo Claro y Modo Oscuro y paleta rápida. Botón de Ayuda accesible con F1. Protección de cambios sin guardar antes de cerrar modales.",
  },
  {
    section: "general",
    heading: "Atajos de Teclado",
    content:
      "Atajos de teclado rápidos: F1 ayuda, Ctrl + O configuración, Ctrl + T tema claro/oscuro, Ctrl + K paleta de búsqueda rápida, Ctrl + N nuevo registro contextual, Alt + flecha izquierda/derecha (Cmd + flecha en macOS) para navegar atrás y adelante en el historial, Ctrl + 1 a Ctrl + 4 navegación entre vistas.",
  },
  {
    section: "general",
    heading: "¿Dónde están mis datos?",
    content:
      "Archivo inventory.db en Windows %APPDATA%\\com.herre.tauri-inventory-manager\\inventory.db, Linux ~/.config/com.herre.tauri-inventory-manager/inventory.db, macOS ~/Library/Application Support/com.herre.tauri-inventory-manager/inventory.db. Copias de seguridad desde Configuración > Respaldos y seguridad.",
  },
  {
    section: "dashboard",
    heading: "Tarjetas de Indicadores (KPIs)",
    content:
      "Panel de control con tarjetas de Productos activos, Stock bajo / agotado, total de Movimientos históricos y Proveedores dados de alta.",
  },
  {
    section: "dashboard",
    heading: "Paneles Informativos y Accesos Rápidos",
    content:
      "Panel Stock por agotarse con los 10 productos críticos y enlace Ver todos. Panel Movimientos recientes con las últimas 10 operaciones (Entrada verde, Salida roja, Anulado). Accesos rápidos superiores: Registrar movimiento, Nuevo producto y Nuevo proveedor.",
  },
  {
    section: "products",
    heading: "Clasificación de Estados de Stock",
    content:
      "Estados de stock: Sin stock (<= 0), Bajo (<= límite bajo), Medio (<= límite medio) y Alto (> límite medio). Cada producto puede personalizar sus propios límites o heredar los Límites Globales de Stock, o ignorar alertas.",
  },
  {
    section: "products",
    heading: "Presentaciones y Factores de Conversión",
    content:
      "Unidades, packs, cajas, pallets, kilos, litros. Todo producto debe tener exactamente una presentación base con factor 1. Las demás multiplican su cantidad por el factor de conversión (ej. Caja x 12 tiene factor 12).",
  },
  {
    section: "products",
    heading: "Integridad, Archivado, Eliminación y Duplicados",
    content:
      "Inmutabilidad de factores usados con historial. Un producto solo puede archivarse con stock 0. Desde el filtro Archivados se puede restaurar o eliminar definitivamente con la contraseña de administración conservando movimientos. Recuperación rápida de duplicados.",
  },
  {
    section: "products",
    heading: "Acciones Rápidas, Paginación y Exportación CSV / PDF",
    content:
      "Accesos en cada fila: entrada (+), salida (-), ver movimientos, editar (lápiz) y archivar. Paginación de 50 productos por página con búsqueda sin tildes ni mayúsculas y menú Exportar para descargar el catálogo en CSV (Excel) o PDF multipágina.",
  },
  {
    section: "movements",
    heading: "Entradas, Salidas y Ajustes de Inventario",
    content:
      "Entrada de stock suma existencias y permite asociar un Proveedor. Salida de stock descuenta existencias sin permitir saldos negativos ni proveedor. Ajuste de inventario requiere un Motivo del ajuste obligatorio para roturas, mermas o diferencias de conteo.",
  },
  {
    section: "movements",
    heading: "Cantidad: enteros, fracciones y previsualización",
    content:
      "El campo Cantidad acepta números enteros por defecto y habilita decimales (hasta 6) cuando el producto opera con fracciones. No se admiten separadores de miles. Previsualización dinámica de stock actual, operación y stock resultante.",
  },
  {
    section: "movements",
    heading: "Ficha de Detalle y Anulación Segura",
    content:
      "Haz clic en un movimiento para ver su detalle completo, editar el proveedor inline o anularlo con motivo obligatorio revirtiendo el stock atómicamente. Eliminación en lote de movimientos por cantidad o fechas con contraseña de administrador sin alterar el stock.",
  },
  {
    section: "movements",
    heading: "Filtros, Archivados, Paginación y Exportación CSV / PDF",
    content:
      "Filtros por tipo (Todos, Entradas, Salidas), búsqueda sin tildes, selector de producto y proveedor (incluidos archivados), rango de fechas Desde / Hasta con validación, estado (Vigentes / Anulados) y botón Limpiar filtros. Exportación de movimientos filtrados a CSV y PDF multipágina.",
  },
  {
    section: "suppliers",
    heading: "Gestión de Proveedores, Contactos y Exportación CSV / PDF",
    content:
      "Nombre único, edición rápida haciendo clic en la fila, múltiples canales de contacto (teléfonos, WhatsApp, email, dirección), observaciones comerciales, archivado sin pérdida histórica, restauración, eliminación definitiva con contraseña, registro rápido de entradas y exportación del directorio a CSV y PDF.",
  },
  {
    section: "settings",
    heading: "Límites Globales, Acento, Vista por Defecto y Paginación",
    content:
      "Configura Límites Globales de Stock (0 <= Bajo < Medio), Color de Acento entre 7 paletas (Azul, Violeta, Esmeralda, Ámbar, Rosa, Teal, Gris), Vista por Defecto al abrir y Movimientos por Página (25, 50, 100 o 200).",
  },
  {
    section: "settings",
    heading: "Categorías e Iconos",
    content:
      "Personaliza categorías con colores distintivos y más de 50 iconos. Al eliminar una categoría, sus productos pasan a Sin categoría sin perderse.",
  },
  {
    section: "settings",
    heading: "Copias de Seguridad, Auto-Backup y Contraseña de Administrador",
    content:
      "Crear respaldo manual (.db), restaurar respaldo con validación de integridad y recuperación automática, respaldos automáticos diarios con rotación en la carpeta backups, y cambio de contraseña de administrador (inicial admin).",
  },
  {
    section: "faq",
    heading: "¿Por qué el sistema dice que un producto ya existe si no lo veo en la lista?",
    content:
      "Probablemente ese producto fue archivado anteriormente. Activa el filtro Archivados en Productos y pulsa Restaurar, o usa el botón Ver registro existente (archivado).",
    faqIndex: 0,
  },
  {
    section: "faq",
    heading: "¿Por qué no puedo cambiar el factor de conversión o la unidad base?",
    content:
      "Porque el producto ya posee movimientos asentados en su historial. Alterar un factor retroactivamente falsearía saldos anteriores. Añade una nueva presentación.",
    faqIndex: 1,
  },
  {
    section: "faq",
    heading: "¿Por qué el botón de archivar producto está deshabilitado?",
    content:
      "Por seguridad contable un producto solo se puede archivar si su stock es exactamente 0. Realiza una Salida o Ajuste de inventario para llevar el stock a cero.",
    faqIndex: 2,
  },
  {
    section: "faq",
    heading: "¿Puedo eliminar un movimiento si me equivoqué en la cantidad o producto?",
    content:
      "Lo correcto es Anular el movimiento con el icono de deshacer e ingresando el motivo para revertir el stock. Para purgar historial en lote usa Eliminar movimientos con contraseña de administrador.",
    faqIndex: 3,
  },
  {
    section: "faq",
    heading: "¿Por qué el sistema me impide anular una Entrada de mercadería?",
    content:
      "Anular una Entrada resta stock de las existencias actuales. Si salidas posteriores consumieron esa mercadería, el saldo caería por debajo de cero y se bloquea.",
    faqIndex: 4,
  },
  {
    section: "faq",
    heading: "¿Cómo traslado mi inventario a otra computadora?",
    content:
      "En Configuración > Respaldos y seguridad pulsa Crear respaldo, guarda el archivo .db en un USB o nube, instala la app en la nueva computadora y usa Restaurar respaldo.",
    faqIndex: 5,
  },
];

const NORMALIZED_ENTRIES = HELP_ENTRIES.map((entry) => ({
  entry,
  searchable: normalizeSearch(`${entry.heading} ${entry.content}`),
}));

export function searchHelpEntries(query: string): HelpEntry[] {
  const norm = normalizeSearch(query);
  if (!norm) return [];
  const terms = norm.split(" ").filter(Boolean);
  return NORMALIZED_ENTRIES.filter(({ searchable }) =>
    terms.every((term) => searchable.includes(term)),
  ).map(({ entry }) => entry);
}
