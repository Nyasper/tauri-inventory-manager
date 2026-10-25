/**
 * Señal compartida para avisar de que la base de datos cambió de forma global
 * (por ejemplo, al restaurar un respaldo) y que las vistas con caché propia
 * deben recargarla.
 */
class AppDataService {
  /** Se incrementa cada vez que cambia el conjunto de datos de la aplicación. */
  version = $state(0);

  notifyChanged(): void {
    this.version += 1;
  }
}

export const appDataService = new AppDataService();
