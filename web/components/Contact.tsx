export const CODE = 'https://github.com/Abdalla-Eldoumani/lowstack'

/** An address for questions, if whoever builds the site has given one. */
const EMAIL = process.env.CONTACT

export function Contact({ write = 'write' }: { write?: string }) {
  return (
    <a href={EMAIL ? `mailto:${EMAIL}` : `${CODE}/issues`}>
      {write} to us{!EMAIL && ' on GitHub'}
    </a>
  )
}
