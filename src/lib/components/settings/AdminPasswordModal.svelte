<script lang="ts">
  import Modal from "#lib/components/ui/Modal.svelte";
  import Input from "#lib/components/ui/Input.svelte";
  import Button from "#lib/components/ui/Button.svelte";
  import { KeyRound } from "@lucide/svelte";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { changeDeletePassword } from "#lib/services/db.service.js";
  import { errorMessage } from "#lib/utils/errors.js";

  let currentPassword = $state("");
  let newPassword = $state("");
  let confirmPassword = $state("");
  let isSaving = $state(false);
  let error = $state("");

  const canChange = $derived(
    currentPassword.trim() !== "" &&
      newPassword.trim() !== "" &&
      newPassword === confirmPassword &&
      !isSaving,
  );

  const dirty = $derived(currentPassword !== "" || newPassword !== "" || confirmPassword !== "");

  async function updatePassword() {
    if (!canChange) return;
    isSaving = true;
    error = "";
    try {
      await changeDeletePassword(currentPassword, newPassword);
      modalService.close();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      isSaving = false;
    }
  }
</script>

<Modal
  title="Cambiar contraseña de administrador"
  onClose={() => modalService.close()}
  hasUnsavedChanges={dirty}
  isBusy={isSaving}
>
  <form
    id="admin-password-form"
    onsubmit={(e) => {
      e.preventDefault();
      void updatePassword();
    }}
  >
    <p class="hint">
      La contraseña de administrador protege la eliminación masiva de movimientos y la eliminación
      definitiva de productos y proveedores archivados. La inicial es «admin».
    </p>
    <div>
      <Input label="Contraseña actual" type="password" bind:value={currentPassword} />
    </div>
    <div class="grid">
      <div>
        <Input label="Nueva contraseña" type="password" bind:value={newPassword} />
      </div>
      <div>
        <Input label="Repetir nueva contraseña" type="password" bind:value={confirmPassword} />
      </div>
    </div>
    {#if newPassword !== "" && confirmPassword !== "" && newPassword !== confirmPassword}
      <p class="validation" role="status">Las contraseñas nuevas no coinciden.</p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </form>

  {#snippet footer()}
    <Button variant="secondary" disabled={isSaving} onclick={() => modalService.requestClose()}>
      Cancelar
    </Button>
    <Button type="submit" form="admin-password-form" icon={KeyRound} disabled={!canChange}>
      {isSaving ? "Cambiando…" : "Cambiar contraseña"}
    </Button>
  {/snippet}
</Modal>

<style>
  .hint {
    color: var(--text-muted);
    font-size: 0.8125rem;
    margin-bottom: 0.75rem;
  }

  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
    margin-top: 0.75rem;
  }

  .validation {
    margin-top: 0.5rem;
    color: var(--warning);
    font-size: 0.8125rem;
  }

  .error {
    margin-top: 0.5rem;
    color: var(--danger);
    font-size: 0.8125rem;
  }
</style>
