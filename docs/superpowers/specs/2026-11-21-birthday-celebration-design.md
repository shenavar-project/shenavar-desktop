# Birthday celebration (1405/08/30)

Asked: "When it's my birthday, show me a very cool animation and say happy birthday to me! And happy birthday to them
from me." Asked back: Shenavar can't message colleagues, so "from me" is **a card with a ready greeting signed with the
user's name and «کپی پیام»**, to paste wherever they chat.

## When

- The user's own: the profile says today is their birthday (`ProfileDto::days_to_birthday == Some(0)`, from the birth date
  on the system's profile page). Colleagues': the names the system's home page greets today (`birthdays_today`, without
  the user).
- Once a day each, by itself, the first time the window is up that day (kept in localStorage `party`, a convenience: losing
  it only shows the celebration again). Never over another dialog: it waits for the slides, the lotus, the confirm dialog,
  the report and the secret room. The user's own comes first; the colleagues' card follows it.
- Again on request: Today's birthday line becomes a button. Opening it there counts as shown today (it doesn't open again
  by itself that day, say when «کارت تولد همکاران» is turned on afterwards).

## The user's own: «تولدت مبارک»

- Full window. A burst of confetti from both lower corners, then a slow rain; balloons rising and swaying; a card with a
  cake whose candles flicker (the age's digits as candles when the age is known, else three thin ones); the title «تولدت
  مبارک، ‹first name›!» coming in word by word (never letter by letter: Persian letters join); the age line.
- Interactive: «فوت کن» (or a press on the cake) blows the candles out: the flames go, smoke rises, fireworks burst, a second
  confetti wave, the line turns to «آرزویت برآورده شود!», and the user's chosen sound plays «پاورآپ» if notification sounds
  are on. A press anywhere off the card throws a small burst of confetti there. «ممنون!» or Esc closes.
- Reduced motion: no confetti, balloons or fireworks; the cake and the words stand still.

## Colleagues': a card

- Lighter: a few balloons and one confetti burst. «امروز تولد ‹names› است», then for each colleague the greeting:
  «تولدت مبارک ‹name› عزیز! 🎂 / سالی پر از سلامتی، شادی و موفقیت برایت آرزو می‌کنم. / ‹the user's name›» and «کپی پیام»
  (the app's clipboard command), which turns to «کپی شد» for a moment. Nothing is sent.

## Not done

- No sending: no chat account of a colleague is known.
- No microphone "blow" detection.
