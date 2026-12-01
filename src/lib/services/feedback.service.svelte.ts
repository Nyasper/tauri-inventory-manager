class FeedbackService {
  message = $state("");
  isError = $state(false);
  private timer: ReturnType<typeof setTimeout> | undefined;

  success(message: string) {
    this.show(message, false);
  }

  error(message: string) {
    this.show(message, true);
  }

  dismiss() {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.message = "";
    this.isError = false;
  }

  private show(message: string, isError: boolean) {
    clearTimeout(this.timer);
    this.timer = undefined;
    this.message = message;
    this.isError = isError;
    if (!isError) {
      this.timer = setTimeout(() => this.dismiss(), 4000);
    }
  }
}

export const feedbackService = new FeedbackService();
