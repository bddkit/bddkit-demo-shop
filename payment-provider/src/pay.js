// Sends the card and waits for the result, without leaving the page.
const form = document.querySelector("form");

if (form) {
  const card = form.querySelector("input");
  const button = form.querySelector("button");
  const message = document.getElementById("message");
  const progress = form.querySelector("[role=status]");
  const label = button.textContent;
  const NO_ANSWER = "Tollgate Pay did not answer. Try again.";

  const checking = (on) => {
    button.disabled = on;
    card.readOnly = on;
    button.textContent = on ? "Checking the card" : label;
    // A screen reader is not told what a disabled button says.
    progress.textContent = on ? "Checking the card" : "";
  };

  const refuse = (text, invalid) => {
    checking(false);
    message.textContent = text;
    if (invalid) card.setAttribute("aria-invalid", "true");
    card.focus();
  };

  const wait = async () => {
    for (;;) {
      await new Promise((done) => setTimeout(done, 500));
      let now;
      try {
        const answer = await fetch(`${location.pathname}/status`);
        // The provider no longer knows the payment: the page says so.
        if (answer.status === 404) return location.reload();
        if (!answer.ok) continue;
        now = await answer.json();
      } catch {
        continue;
      }
      if (now.status === "processing") continue;
      if (now.status === "open") return refuse("The card was declined. Try another card.", true);
      const back = document.querySelector(".back a");
      // Back from the shop then skips this page.
      if (now.status === "paid" && back) return location.replace(back.href);
      return location.reload();
    }
  };

  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    message.textContent = "";
    card.removeAttribute("aria-invalid");
    checking(true);
    let answer;
    try {
      answer = await fetch(location.pathname, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ card: card.value.replace(/\s/g, "") }),
      });
    } catch {
      return refuse(NO_ANSWER);
    }
    if (answer.status === 202) return wait();
    if (answer.status === 422) return refuse("This card is not one of the test cards.", true);
    // Paid, cancelled, processing elsewhere or forgotten: the page says which.
    if (answer.status === 404 || answer.status === 409) return location.reload();
    refuse(NO_ANSWER);
  });

  if (form.dataset.status === "processing") {
    checking(true);
    wait();
  }

  // A page restored by Back shows what was, not what is.
  addEventListener("pageshow", (event) => event.persisted && location.reload());
}
