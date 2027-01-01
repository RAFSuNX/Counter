'use strict';

// The English text is the key. A text missing here is shown in English.
const BENGALI = {
  // Navigation and headings
  'Main': 'প্রধান মেনু', 'Dashboard': 'ড্যাশবোর্ড', 'Products': 'পণ্য', 'Product': 'পণ্য', 'Imports': 'ইমপোর্ট', 'Activity': 'কার্যকলাপ',
  'Assistant': 'সহকারী', 'Account': 'অ্যাকাউন্ট', 'Language': 'ভাষা', 'Signed in as': 'সাইন ইন করা আছে:', 'Try again': 'আবার চেষ্টা করুন',
  'Import cost by month': 'মাস অনুযায়ী ইমপোর্ট খরচ', 'Last 12 months': 'গত ১২ মাস', 'Missing photos': 'ছবি নেই', 'See all': 'সব দেখুন',
  'Recent activity': 'সাম্প্রতিক কার্যকলাপ', 'Latest imports': 'সর্বশেষ ইমপোর্ট', 'Import history': 'ইমপোর্টের ইতিহাস',

  // Buttons and fields
  'Add stock': 'স্টক যোগ করুন', 'Export CSV': 'CSV ডাউনলোড', 'Edit': 'সম্পাদনা', 'Delete': 'মুছুন', 'Save': 'সংরক্ষণ করুন', 'Cancel': 'বাতিল',
  'Close': 'বন্ধ করুন', 'Undo': 'ফিরিয়ে নিন', 'Undone': 'ফিরিয়ে নেওয়া হয়েছে', 'Clear filters': 'ফিল্টার মুছুন', 'Show older': 'আরও পুরোনো দেখুন',
  'Search article number': 'আর্টিকেল নম্বর খুঁজুন', 'Search person or article number': 'ব্যক্তি বা আর্টিকেল নম্বর খুঁজুন',
  'Photos': 'ছবি', 'All products': 'সব পণ্য', 'Without a photo': 'ছবি ছাড়া', 'Sort by': 'সাজান', 'Article number': 'আর্টিকেল নম্বর',
  'Latest import': 'সর্বশেষ ইমপোর্ট', 'Most pieces': 'সবচেয়ে বেশি পিস', 'Fewest pieces': 'সবচেয়ে কম পিস', 'Highest cost': 'সবচেয়ে বেশি খরচ',
  'Layout': 'বিন্যাস', 'Grid': 'গ্রিড', 'List': 'তালিকা', 'From': 'শুরু', 'To': 'শেষ',
  'Quantity (pieces)': 'পরিমাণ (পিস)', 'Imported on': 'ইমপোর্টের তারিখ', 'Price is': 'দামের ধরন', 'Price': 'দাম', 'Per piece': 'প্রতি পিস',
  'For the whole batch': 'পুরো চালানের', 'Whole batch: {price}': 'পুরো চালান: {price}', 'Per piece: {price}': 'প্রতি পিস: {price}',
  'Photo (optional)': 'ছবি (ঐচ্ছিক)', 'Choose photo': 'ছবি বাছুন', 'No photo chosen': 'কোনো ছবি বাছা হয়নি',

  // Figures and tables
  'Pieces': 'পিস', 'Total cost': 'মোট খরচ', 'Cost this month': 'এ মাসের খরচ', 'Article': 'আর্টিকেল', 'Quantity': 'পরিমাণ', 'Total': 'মোট',
  'Photo': 'ছবি', 'Average price': 'গড় দাম', 'Average': 'গড় দাম', 'Last import': 'শেষ ইমপোর্ট', '{price} per piece': 'প্রতি পিস {price}',
  '{n} piece': '{n} পিস', '{n} pieces': '{n} পিস', '{n} product': '{n}টি পণ্য', '{n} products': '{n}টি পণ্য',
  '{n} import': '{n}টি ইমপোর্ট', '{n} imports': '{n}টি ইমপোর্ট', '{n} photo': '{n}টি ছবি', '{n} photos': '{n}টি ছবি',
  'total cost {price}': 'মোট খরচ {price}',
  'Article ID': 'আর্টিকেল আইডি', 'Import ID': 'ইমপোর্ট আইডি', 'Price ID': 'দামের আইডি', 'Price per piece': 'প্রতি পিসের দাম', 'Total price': 'মোট দাম',
  'Record ID {id}': 'রেকর্ড আইডি {id}', 'Photo ID {id}': 'ছবির আইডি {id}', 'Import ID {id}': 'ইমপোর্ট আইডি {id}', 'Price ID {id}': 'দামের আইডি {id}',

  // Empty pages and problems
  'Could not reload the inventory. These figures may be out of date.': 'ইনভেন্টরি আবার লোড করা যায়নি। এই হিসাব পুরোনো হতে পারে।',
  'Could not load the inventory.': 'ইনভেন্টরি লোড করা যায়নি।', 'Could not load the activity.': 'কার্যকলাপ লোড করা যায়নি।',
  'One product has no photo, so photo search cannot find it.': 'একটি পণ্যের ছবি নেই, তাই ছবি দিয়ে খুঁজলে এটি পাওয়া যাবে না।',
  '{n} products have no photo, so photo search cannot find them.': '{n}টি পণ্যের ছবি নেই, তাই ছবি দিয়ে খুঁজলে এগুলো পাওয়া যাবে না।',
  'Every product has a photo.': 'সব পণ্যের ছবি আছে।', 'Products without a photo are listed here.': 'যেসব পণ্যের ছবি নেই, সেগুলো এখানে দেখাবে।',
  'No stock recorded yet.': 'এখনও কোনো স্টক যোগ করা হয়নি।', 'Add your first stock': 'প্রথম স্টক যোগ করুন',
  'Nothing imported in the last 12 months.': 'গত ১২ মাসে কিছু ইমপোর্ট হয়নি।', 'No product matches these filters.': 'এই ফিল্টারে কোনো পণ্য নেই।',
  'No products yet. Adding stock creates them.': 'এখনও কোনো পণ্য নেই। স্টক যোগ করলে পণ্য তৈরি হবে।',
  'This product does not exist, or its last import was deleted.': 'এই পণ্যটি নেই, অথবা এর শেষ ইমপোর্ট মুছে ফেলা হয়েছে।', 'Back to products': 'পণ্যে ফিরে যান',
  'No import matches these filters.': 'এই ফিল্টারে কোনো ইমপোর্ট নেই।', 'No imports yet.': 'এখনও কোনো ইমপোর্ট নেই।',
  'Nothing yet.': 'এখনও কিছু নেই।', 'No activity found.': 'কোনো কার্যকলাপ পাওয়া যায়নি।',

  // Photos
  'No photo': 'ছবি নেই', 'No photo yet': 'এখনও ছবি নেই', 'Photo of {article}': '{article}-এর ছবি', 'Photo {n}': 'ছবি {n}', 'Enlarge photo': 'ছবি বড় করুন',
  'Add photo': 'ছবি যোগ করুন', 'Delete photo': 'ছবি মুছুন', 'Saving photo…': 'ছবি সংরক্ষণ হচ্ছে…', 'Photo added': 'ছবি যোগ হয়েছে', 'Photo deleted': 'ছবি মোছা হয়েছে',
  'Photos from several angles make photo search more reliable.': 'কয়েক দিক থেকে তোলা ছবি দিলে ছবি দিয়ে খোঁজা আরও নির্ভুল হয়।',
  'That file could not be read as an image.': 'ফাইলটি ছবি হিসেবে খোলা যায়নি।',

  // Changing records
  'Saved {pieces} of {article}': '{article}: {pieces} সংরক্ষণ হয়েছে', 'Saved {pieces} of {article} (new product)': '{article}: {pieces} সংরক্ষণ হয়েছে (নতুন পণ্য)',
  'Edit import of {article}': '{article}-এর ইমপোর্ট সম্পাদনা', 'Import updated': 'ইমপোর্ট আপডেট হয়েছে',
  'Delete this import of {article}?': '{article}-এর এই ইমপোর্ট মুছবেন?', 'Import deleted': 'ইমপোর্ট মোছা হয়েছে',
  '{pieces} from {date}. This cannot be undone.': '{date} তারিখের {pieces}। মুছলে আর ফেরত আনা যাবে না।',
  'It is the only import, so the product and its photos are deleted too.': 'এটিই একমাত্র ইমপোর্ট, তাই পণ্য ও তার ছবিও মুছে যাবে।',
  'Change article': 'আর্টিকেল বদলান', 'Its imports, prices and photos stay with it.': 'এর ইমপোর্ট, দাম ও ছবি আগের মতোই থাকবে।',
  'Article changed': 'আর্টিকেল বদলানো হয়েছে', 'Delete this photo of {article}?': '{article}-এর এই ছবি মুছবেন?',

  // Activity
  'Type of activity': 'কার্যকলাপের ধরন', 'All activity': 'সব কার্যকলাপ', 'Imports and prices': 'ইমপোর্ট ও দাম', 'Article numbers': 'আর্টিকেল নম্বর',
  'Sign-ins and passwords': 'সাইন ইন ও পাসওয়ার্ড', 'Messages to the assistant': 'সহকারীকে লেখা বার্তা', 'Exports': 'ডাউনলোড',
  '{who} added an import of {article}': '{who} {article}-এর ইমপোর্ট যোগ করেছেন', '{who} edited an import of {article}': '{who} {article}-এর ইমপোর্ট সম্পাদনা করেছেন',
  '{who} deleted an import of {article}': '{who} {article}-এর ইমপোর্ট মুছেছেন', '{who} changed the article number of {article}': '{who} {article}-এর আর্টিকেল নম্বর বদলেছেন',
  '{who} added a photo to {article}': '{who} {article}-এর ছবি যোগ করেছেন', '{who} deleted a photo of {article}': '{who} {article}-এর ছবি মুছেছেন',
  '{who} signed in': '{who} সাইন ইন করেছেন', '{who} signed out': '{who} সাইন আউট করেছেন', '{who} changed their password': '{who} পাসওয়ার্ড বদলেছেন',
  'Failed sign-in as {who}': '{who} নামে সাইন ইন ব্যর্থ হয়েছে', '{who} wrote to the assistant': '{who} সহকারীকে লিখেছেন',
  '{who} exported the products': '{who} পণ্যের তালিকা ডাউনলোড করেছেন', '{who} exported the imports': '{who} ইমপোর্টের তালিকা ডাউনলোড করেছেন',
  'unknown user': 'অজানা ব্যবহারকারী', 'Through the assistant': 'সহকারীর মাধ্যমে', 'New product': 'নতুন পণ্য', 'Product deleted too': 'পণ্যটিও মোছা হয়েছে', 'With a photo': 'ছবিসহ',
  'Changes to {article}.': '{article}-এর পরিবর্তন।', 'article {id}': 'আর্টিকেল {id}', 'Show all activity': 'সব কার্যকলাপ দেখুন',

  // Assistant
  'New chat': 'নতুন চ্যাট', 'Attached photo': 'যুক্ত করা ছবি', 'Remove photo': 'ছবি সরান', 'Take a photo': 'ছবি তুলুন', 'Choose a photo': 'ছবি বাছুন',
  'Message': 'বার্তা', 'Write a message': 'বার্তা লিখুন', 'Send': 'পাঠান', 'Record stock or find a product': 'স্টক যোগ করুন বা পণ্য খুঁজুন',
  'Say what came in with its article number, quantity and price. Or add a photo to find out which product it is.': 'কী এসেছে লিখুন: আর্টিকেল নম্বর, পরিমাণ ও দাম। অথবা ছবি দিয়ে জেনে নিন এটি কোন পণ্য।',
  '12 pieces of A-100 came in, total 3000': 'A-100 এর ১২ পিস এসেছে, মোট ৩০০০', 'What did we import this month?': 'এ মাসে কী কী ইমপোর্ট হয়েছে?', 'Which product has the most pieces?': 'কোন পণ্যের সবচেয়ে বেশি পিস আছে?',
  'Updated {article}: {now} (was {before})': '{article} আপডেট হয়েছে: {now} (আগে ছিল {before})', 'Renamed {from} to {article}': '{from} বদলে {article} করা হয়েছে',
  'Saved {article}: {now}': '{article} সংরক্ষণ হয়েছে: {now}', 'Saved {article}: {now} (new product)': '{article} সংরক্ষণ হয়েছে: {now} (নতুন পণ্য)',
  'Added a photo to {article}': '{article}-এর ছবি যোগ হয়েছে', 'Photo saved to {article}': '{article}-এর সংরক্ষিত ছবি',
  'Tap the right one:': 'সঠিকটিতে চাপুন:', 'It is {article}.': 'এটি {article}।', 'Working…': 'কাজ চলছে…',
  'No answer: {problem} Check Imports before sending it again.': 'উত্তর আসেনি: {problem} আবার পাঠানোর আগে ইমপোর্ট পাতা দেখে নিন।',

  // Account and sign-in
  'A sign-in lasts 7 days on each device.': 'প্রতিটি ডিভাইসে সাইন ইন ৭ দিন থাকে।', 'Sign out': 'সাইন আউট', 'Who changed what, and when.': 'কে, কখন, কী বদলেছেন।', 'Open activity': 'কার্যকলাপ দেখুন',
  'Change password': 'পাসওয়ার্ড বদলান', 'Current password': 'বর্তমান পাসওয়ার্ড', 'New password': 'নতুন পাসওয়ার্ড', 'Password changed': 'পাসওয়ার্ড বদলানো হয়েছে',
  'At least 10 characters. Your other devices are signed out.': 'কমপক্ষে ১০টি অক্ষর। আপনার অন্য ডিভাইসগুলো সাইন আউট হয়ে যাবে।',
  'Install Counter': 'Counter ইনস্টল করুন', 'Opens in its own window, with an icon on your home screen or desktop.': 'নিজস্ব উইন্ডোতে খুলবে, হোম স্ক্রিন বা ডেস্কটপে আইকন থাকবে।', 'Install app': 'অ্যাপ ইনস্টল করুন',
  'Sign in · Counter': 'সাইন ইন · Counter', 'Sign in to see and update your inventory.': 'ইনভেন্টরি দেখতে ও আপডেট করতে সাইন ইন করুন।', 'Username': 'ব্যবহারকারীর নাম', 'Password': 'পাসওয়ার্ড', 'Sign in': 'সাইন ইন',
  'Wrong username or password.': 'ব্যবহারকারীর নাম বা পাসওয়ার্ড ভুল।', 'Sign-in failed. Try again.': 'সাইন ইন হয়নি। আবার চেষ্টা করুন।', 'Cannot reach the server.': 'সার্ভারে সংযোগ করা যাচ্ছে না।',

  // Messages from the server
  'The server could not do that. Try again.': 'সার্ভার কাজটি করতে পারেনি। আবার চেষ্টা করুন।', 'Something went wrong.': 'কিছু একটা সমস্যা হয়েছে।', 'Signed out.': 'সাইন আউট হয়েছে।', 'Failed to fetch': 'সার্ভারে সংযোগ করা যাচ্ছে না।',
  'The new password needs at least 10 characters.': 'নতুন পাসওয়ার্ডে কমপক্ষে ১০টি অক্ষর লাগবে।', 'The new password is too long.': 'নতুন পাসওয়ার্ড বেশি লম্বা।',
  'The current password is wrong.': 'বর্তমান পাসওয়ার্ড ভুল।', 'Sign in again.': 'আবার সাইন ইন করুন।',
  'The photo service did not answer, so nothing was saved. Try again.': 'ছবির সার্ভিস সাড়া দেয়নি, তাই কিছু সংরক্ষণ হয়নি। আবার চেষ্টা করুন।',
  'No such product.': 'এই পণ্যটি নেই।', 'No such import.': 'এই ইমপোর্টটি নেই।', 'This product already has that photo.': 'এই পণ্যে ছবিটি আগে থেকেই আছে।',
  'Another product already has that article number.': 'অন্য একটি পণ্যে এই আর্টিকেল নম্বর আছে।', 'The AI request failed.': 'সহকারী উত্তর দিতে পারেনি।', 'article number is empty': 'আর্টিকেল নম্বর খালি।',
};

const LANG = localStorage.getItem('lang') || (navigator.language.startsWith('bn') ? 'bn' : 'en');
// undefined keeps the browser's own way of writing English dates and numbers.
const LOCALE = LANG === 'bn' ? 'bn-BD' : navigator.language.startsWith('bn') ? 'en' : undefined;
document.documentElement.lang = LANG;

const translated = (text) => (LANG === 'bn' && Object.hasOwn(BENGALI, text) ? BENGALI[text] : text);
/** The text in the chosen language, with each {name} replaced by its value. */
const t = (text, values = {}) => translated(text).replace(/\{(\w+)\}/g, (whole, name) => values[name] ?? whole);
/** The same as a list of pieces, for values that are elements. */
const phrase = (text, values) => translated(text).split(/(\{\w+\})/).map((part) => values[part.slice(1, -1)] ?? part);

// The text written in the page itself.
document.title = t(document.title);
const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
while (walker.nextNode()) {
  const node = walker.currentNode;
  const text = node.data.trim();
  if (text && node.parentElement.tagName !== 'SCRIPT') node.data = node.data.replace(text, () => t(text));
}
for (const name of ['placeholder', 'aria-label', 'alt']) {
  for (const node of document.querySelectorAll(`[${name}]`)) node.setAttribute(name, t(node.getAttribute(name)));
}

for (const box of document.querySelectorAll('[data-languages]')) {
  for (const [lang, name] of [['en', 'English'], ['bn', 'বাংলা']]) {
    const choice = Object.assign(document.createElement('button'), { type: 'button', lang, textContent: name });
    choice.setAttribute('aria-pressed', lang === LANG);
    choice.onclick = () => { localStorage.setItem('lang', lang); location.reload(); };
    box.append(choice);
  }
}
