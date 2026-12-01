import type { AnyComponent } from "#lib/types.js";

interface ModalEntry {
  id: number;
  component: AnyComponent;
  props: Record<string, unknown>;
}

type CloseGuardFn = () => Promise<boolean>;

class ModalService {
  modals = $state<ModalEntry[]>([]);

  private nextId = 1;
  private guards = new Map<number, CloseGuardFn>();
  private closingIds = new Set<number>();
  private pendingConfirms = new Map<number, (result: boolean) => void>();

  get topId(): number | undefined {
    return this.modals[this.modals.length - 1]?.id;
  }

  open(component: AnyComponent, props: Record<string, unknown> = {}): number {
    const id = this.nextId++;
    this.modals.push({ id, component, props });
    return id;
  }

  close(id?: number): void {
    if (id === undefined) {
      const removed = this.modals[this.modals.length - 1];
      this.modals.pop();
      if (removed) {
        this.guards.delete(removed.id);
        this.closingIds.delete(removed.id);
        this.resolveConfirm(removed.id);
      }
      return;
    }
    this.modals = this.modals.filter((m) => m.id !== id);
    this.guards.delete(id);
    this.closingIds.delete(id);
    this.resolveConfirm(id);
  }

  closeAll(): void {
    const ids = this.modals.map((m) => m.id);
    this.modals = [];
    this.guards.clear();
    this.closingIds.clear();
    for (const id of ids) this.resolveConfirm(id);
  }

  /**
   * Cierra todos los modales salvo el superior. Se usa antes de restaurar un
   * respaldo para que ningún formulario abierto conserve identificadores de la
   * base de datos anterior.
   */
  closeBelowTop(): void {
    const top = this.modals[this.modals.length - 1];
    if (!top) return;
    for (const modal of [...this.modals]) {
      if (modal.id !== top.id) this.close(modal.id);
    }
  }

  /**
   * Resuelve con `false` una confirmación cuyo modal se cerró por otra vía
   * (programática), para que ninguna promesa de `confirm()` quede pendiente.
   */
  private resolveConfirm(id: number): void {
    const resolve = this.pendingConfirms.get(id);
    if (!resolve) return;
    this.pendingConfirms.delete(id);
    resolve(false);
  }

  /**
   * Registra el guardián de cierre asociado al `modalId` indicado.
   * Devuelve la función para darlo de baja al desmontar el modal.
   */
  registerCloseGuard(modalId: number | undefined, check: CloseGuardFn): () => void {
    if (modalId === undefined) return () => {};
    this.guards.set(modalId, check);
    return () => {
      if (this.guards.get(modalId) === check) {
        this.guards.delete(modalId);
      }
    };
  }

  /**
   * Indica si el modal `id` (o el superior si se omite) puede cerrarse ahora.
   * Consulta su guardián: cambios sin guardar u operaciones en curso lo bloquean.
   */
  async canClose(id?: number): Promise<boolean> {
    const top = this.topId;
    const target = id ?? top;
    if (target === undefined || target !== top) return false;
    const guard = this.guards.get(target);
    return guard ? await guard() : true;
  }

  /** Cierra un modal respetando los cambios sin guardar (solo si es el superior). */
  async requestClose(id?: number): Promise<void> {
    const target = id ?? this.topId;
    if (target === undefined || target !== this.topId) return;
    if (this.closingIds.has(target)) return;
    this.closingIds.add(target);
    try {
      if (!(await this.canClose(target))) return;
      if (this.topId === target) this.close(target);
    } finally {
      this.closingIds.delete(target);
    }
  }

  /** Confirmación estándar para descartar cambios sin guardar. */
  async confirmDiscard(): Promise<boolean> {
    return this.confirm(
      "Se perderán los cambios que no hayas guardado. ¿Quieres cerrar de todos modos?",
      "Descartar cambios",
    );
  }

  async confirm(message: string, title = "¿Estás seguro?"): Promise<boolean> {
    const { default: ConfirmDialog } = await import("#lib/components/ui/ConfirmDialog.svelte");
    return new Promise<boolean>((resolve) => {
      const id = this.open(ConfirmDialog, {
        title,
        message,
        onResult: (result: boolean) => {
          this.pendingConfirms.delete(id);
          this.close(id);
          resolve(result);
        },
      });
      this.pendingConfirms.set(id, resolve);
    });
  }
}

export const modalService = new ModalService();
